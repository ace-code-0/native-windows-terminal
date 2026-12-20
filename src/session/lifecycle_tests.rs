use super::*;
use std::{
    thread,
    time::{Duration, Instant},
};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(45);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(25);

fn size() -> PtySize {
    PtySize {
        rows: 30,
        cols: 100,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn wait_until(timeout: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;

    loop {
        if condition() {
            return true;
        }

        if Instant::now() >= deadline {
            return false;
        }

        thread::sleep(POLL);
    }
}

fn contents(session: &Session) -> String {
    session.screen.lock().unwrap().parser.screen().contents()
}

fn status(session: &Session) -> String {
    session.screen.lock().unwrap().status.clone()
}

#[test]
fn concurrent_session_lifecycle() {
    let mut tabs = TabStrip::new();
    let mut service = SessionService::default();

    tabs.add_tab("Lifecycle test");
    service.sync(&tabs, size());

    let items = tabs.menu_items();
    assert_eq!(items.len(), 2);
    assert_eq!(service.sessions.len(), 2);

    let a = items[0].0;
    let b = items[1].0;

    assert_ne!(a.0, b.0);

    let stop_a = Arc::clone(&service.sessions[&a.0].stop);
    let stop_b = Arc::clone(&service.sessions[&b.0].stop);

    assert!(
        wait_until(STARTUP_TIMEOUT, || {
            status(&service.sessions[&a.0]).is_empty() && status(&service.sessions[&b.0]).is_empty()
        }),
        "Startup failed: A={:?}, B={:?}",
        status(&service.sessions[&a.0]),
        status(&service.sessions[&b.0]),
    );

    // Split the markers so command echo cannot pass the test.
    const MARKER_A: &str = "NWT_REGRESSION_ALPHA_12345";
    const MARKER_B: &str = "NWT_REGRESSION_BRAVO_67890";

    service.send(a, b"Write-Output ('NWT_REGRESSION_' + 'ALPHA_12345')\r");

    service.send(b, b"Write-Output ('NWT_REGRESSION_' + 'BRAVO_67890')\r");

    assert!(
        wait_until(STARTUP_TIMEOUT, || {
            contents(&service.sessions[&a.0]).contains(MARKER_A)
                && contents(&service.sessions[&b.0]).contains(MARKER_B)
        }),
        "Shell output missing: A={:?}, B={:?}",
        contents(&service.sessions[&a.0]),
        contents(&service.sessions[&b.0]),
    );

    assert!(!contents(&service.sessions[&a.0]).contains(MARKER_B));
    assert!(!contents(&service.sessions[&b.0]).contains(MARKER_A));

    // Repeated synchronization must preserve existing sessions.
    for _ in 0..20 {
        service.sync(&tabs, size());
    }

    assert_eq!(service.sessions.len(), 2);
    assert!(Arc::ptr_eq(&stop_a, &service.sessions[&a.0].stop,));
    assert!(Arc::ptr_eq(&stop_b, &service.sessions[&b.0].stop,));

    // Closing one tab must not stop the other session.
    tabs.close_tab(0);
    service.sync(&tabs, size());

    assert_eq!(service.sessions.len(), 1);
    assert!(!service.sessions.contains_key(&a.0));
    assert!(stop_a.load(Ordering::Acquire));
    assert!(!stop_b.load(Ordering::Acquire));

    worker::join_before(&stop_a, Instant::now() + SHUTDOWN_TIMEOUT)
        .expect("First session failed to shut down");

    service.shutdown();

    assert!(service.sessions.is_empty());
    assert!(stop_b.load(Ordering::Acquire));

    worker::join_before(&stop_b, Instant::now() + SHUTDOWN_TIMEOUT)
        .expect("Remaining session failed to shut down");
}

#[test]
fn close_during_startup() {
    let mut stops = Vec::new();

    for _ in 0..5 {
        let session = Session::start(size());

        stops.push(Arc::clone(&session.stop));

        // Close immediately without waiting for shell startup.
        drop(session);
    }

    let deadline = Instant::now() + SHUTDOWN_TIMEOUT;

    for stop in stops {
        assert!(stop.load(Ordering::Acquire));

        worker::join_before(&stop, deadline).expect("Immediately closed session leaked a worker");
    }
}
