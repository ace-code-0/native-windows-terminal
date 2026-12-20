use std::{
    io::{self, Read, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

use super::{Control, Screen};

const POLL: Duration = Duration::from_millis(30);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

struct Worker {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

static WORKERS: Mutex<Vec<Worker>> = Mutex::new(Vec::new());

pub(super) fn spawn(stop: Arc<AtomicBool>, task: impl FnOnce() + Send + 'static) -> io::Result<()> {
    let handle = thread::Builder::new()
        .name("nwt-session".into())
        .spawn(task)?;

    WORKERS.lock().unwrap().push(Worker { stop, handle });
    Ok(())
}

pub(super) fn reap_finished() {
    let mut workers = WORKERS.lock().unwrap();

    let mut i = 0;
    while i < workers.len() {
        if workers[i].handle.is_finished() {
            let worker = workers.swap_remove(i);
            let _ = worker.handle.join();
        } else {
            i += 1;
        }
    }
}

pub(super) fn finish_shutdown() {
    {
        let workers = WORKERS.lock().unwrap();
        for worker in workers.iter() {
            worker.stop.store(true, Ordering::Release);
        }
    }

    let deadline = Instant::now() + SHUTDOWN_TIMEOUT;

    loop {
        reap_finished();

        if WORKERS.lock().unwrap().is_empty() {
            return;
        }

        if Instant::now() >= deadline {
            let path = std::env::temp_dir().join("nwt-session.log");

            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = writeln!(file, "Session shutdown timed out");
            }

            return;
        }

        thread::sleep(POLL);
    }
}

fn write_input(mut writer: impl Write, input: Receiver<Vec<u8>>, stop: &AtomicBool) {
    while !stop.load(Ordering::Acquire) {
        match input.recv_timeout(POLL) {
            Ok(bytes) => {
                if stop.load(Ordering::Acquire) {
                    break;
                }

                if writer.write_all(&bytes).is_err() || writer.flush().is_err() {
                    break;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

pub(super) fn run_session(
    size: PtySize,
    input: Receiver<Vec<u8>>,
    control: Receiver<Control>,
    response_input: Sender<Vec<u8>>,
    screen: Arc<Mutex<Screen>>,
    dirty: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) -> Result<(), Box<dyn std::error::Error>> {
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }

    let pty = native_pty_system().openpty(size)?;
    let mut reader = pty.master.try_clone_reader()?;
    let writer = pty.master.take_writer()?;

    let output_screen = Arc::clone(&screen);
    let output_dirty = Arc::clone(&dirty);

    let output_worker = thread::Builder::new()
        .name("nwt-output".into())
        .spawn(move || {
            let mut buffer = [0u8; 8192];

            while let Ok(count) = reader.read(&mut buffer) {
                if count == 0 {
                    break;
                }

                let responses = {
                    let Ok(mut screen) = output_screen.lock() else {
                        continue;
                    };

                    screen.parser.process(&buffer[..count]);
                    screen.parser.take_responses()
                };

                if !responses.is_empty() {
                    let _ = response_input.send(responses);
                }

                output_dirty.store(true, Ordering::Release);
            }
        })?;

    let input_stop = Arc::clone(&stop);

    let input_worker = match thread::Builder::new()
        .name("nwt-input".into())
        .spawn(move || write_input(writer, input, &input_stop))
    {
        Ok(worker) => worker,
        Err(error) => {
            stop.store(true, Ordering::Release);
            drop(pty.slave);
            drop(pty.master);
            let _ = output_worker.join();
            return Err(error.into());
        }
    };

    let master = pty.master;
    let slave = pty.slave;

    let result = (|| -> Result<String, Box<dyn std::error::Error>> {
        if stop.load(Ordering::Acquire) {
            return Ok("Session closed".into());
        }

        let command = CommandBuilder::new(crate::config::current().profile.executable());
        let mut child = slave.spawn_command(command)?;
        drop(slave);

        screen.lock().unwrap().status.clear();
        dirty.store(true, Ordering::Release);

        loop {
            if stop.load(Ordering::Acquire) {
                child.kill()?;
                child.wait()?;
                return Ok("Session closed".into());
            }

            match child.try_wait() {
                Ok(Some(status)) => {
                    return Ok(format!("Process exited: {status}"));
                }
                Err(error) => {
                    if child.kill().is_ok() {
                        let _ = child.wait();
                    }
                    return Err(error.into());
                }
                Ok(None) => {}
            }

            match control.recv_timeout(POLL) {
                Ok(Control::Resize(size)) => {
                    if master.resize(size).is_ok() {
                        screen.lock().unwrap().parser.set_size(size.rows, size.cols);

                        dirty.store(true, Ordering::Release);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    stop.store(true, Ordering::Release);
                }
            }
        }
    })();

    stop.store(true, Ordering::Release);

    // Keep the output reader alive while ConPTY closes.
    drop(master);

    let _ = output_worker.join();
    let _ = input_worker.join();

    screen.lock().unwrap().status = result?;
    dirty.store(true, Ordering::Release);

    Ok(())
}

#[cfg(test)]
pub(super) fn join_before(stop: &Arc<AtomicBool>, deadline: Instant) -> Result<(), String> {
    loop {
        let finished = {
            let mut workers = WORKERS.lock().unwrap();

            let index = workers
                .iter()
                .position(|worker| Arc::ptr_eq(&worker.stop, stop))
                .ok_or("Session worker is not registered")?;

            if workers[index].handle.is_finished() {
                Some(workers.swap_remove(index))
            } else {
                None
            }
        };

        if let Some(worker) = finished {
            return worker
                .handle
                .join()
                .map_err(|_| "Session worker panicked".into());
        }

        if Instant::now() >= deadline {
            return Err("Session worker shutdown timed out".into());
        }

        thread::sleep(POLL);
    }
}
