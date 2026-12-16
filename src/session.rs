use std::{
    collections::HashMap,
    io::{Read, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

use crate::tabs::{TabId, TabStrip};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

struct Screen {
    parser: vt100::Parser,
    status: String,
}

pub struct Frame {
    pub cells: Vec<Vec<vt100::Cell>>,
    pub cursor: Option<(u16, u16)>,
    pub status: String,
}

enum Control {
    Resize(PtySize),
}

struct Session {
    screen: Arc<Mutex<Screen>>,
    dirty: Arc<AtomicBool>,
    input: Sender<Vec<u8>>,
    control: Sender<Control>,
    size: PtySize,
}

impl Session {
    fn start(size: PtySize) -> Self {
        let screen = Arc::new(Mutex::new(Screen {
            parser: vt100::Parser::new(size.rows, size.cols, 1000),
            status: "Starting PowerShell 7...".into(),
        }));

        let dirty = Arc::new(AtomicBool::new(true));

        let (input, input_rx) = mpsc::channel();
        let (control, control_rx) = mpsc::channel();

        let shared = Arc::clone(&screen);
        let changed = Arc::clone(&dirty);

        thread::spawn(move || {
            if let Err(error) = run_session(
                size,
                input_rx,
                control_rx,
                Arc::clone(&shared),
                Arc::clone(&changed),
            ) {
                shared.lock().unwrap().status = format!("Session error: {error}");
                changed.store(true, Ordering::Release);
            }
        });

        Self {
            screen,
            dirty,
            input,
            control,
            size,
        }
    }

    fn resize(&mut self, size: PtySize) {
        if self.size.rows == size.rows && self.size.cols == size.cols {
            return;
        }

        self.size = size;
        let _ = self.control.send(Control::Resize(size));
    }

    fn frame(&self) -> Frame {
        let screen = self.screen.lock().unwrap();
        let terminal = screen.parser.screen();
        let (rows, cols) = terminal.size();

        Frame {
            cells: (0..rows)
                .map(|row| {
                    (0..cols)
                        .filter_map(|col| terminal.cell(row, col).cloned())
                        .collect()
                })
                .collect(),
            cursor: if screen.status.is_empty() && !terminal.hide_cursor() {
                Some(terminal.cursor_position())
            } else {
                None
            },
            status: screen.status.clone(),
        }
    }
}

fn run_session(
    size: PtySize,
    input: Receiver<Vec<u8>>,
    control: Receiver<Control>,
    screen: Arc<Mutex<Screen>>,
    dirty: Arc<AtomicBool>,
) -> Result<(), Box<dyn std::error::Error>> {
    let pty = native_pty_system().openpty(size)?;

    let mut reader = pty.master.try_clone_reader()?;
    let mut writer = pty.master.take_writer()?;

    writer.write_all(b"\x1b[1;1R")?;
    writer.flush()?;

    // No profile overrides or injected prompt hooks.
    let command = CommandBuilder::new("pwsh.exe");

    let mut child = pty.slave.spawn_command(command)?;
    drop(pty.slave);

    screen.lock().unwrap().status.clear();
    dirty.store(true, Ordering::Release);

    let output_screen = Arc::clone(&screen);
    let output_dirty = Arc::clone(&dirty);

    // Output must remain drained independently of process control.
    thread::spawn(move || {
        let mut buffer = [0u8; 8192];

        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => {
                    output_screen
                        .lock()
                        .unwrap()
                        .parser
                        .process(&buffer[..count]);

                    output_dirty.store(true, Ordering::Release);
                }
                Err(_) => break,
            }
        }
    });

    // Blocking pipe writes never run on the UI thread.
    thread::spawn(move || {
        while let Ok(bytes) = input.recv() {
            if writer.write_all(&bytes).is_err() {
                break;
            }

            if writer.flush().is_err() {
                break;
            }
        }
    });

    let result = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                break format!("Process exited: {status}");
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();

                break format!("Process error: {error}");
            }
            Ok(None) => {}
        }

        match control.recv_timeout(Duration::from_millis(30)) {
            Ok(Control::Resize(size)) => {
                if pty.master.resize(size).is_ok() {
                    screen.lock().unwrap().parser.set_size(size.rows, size.cols);

                    dirty.store(true, Ordering::Release);
                }
            }

            Err(RecvTimeoutError::Timeout) => {}

            Err(RecvTimeoutError::Disconnected) => {
                let _ = child.kill();
                let _ = child.wait();

                break "Session closed".into();
            }
        }
    };

    drop(pty.master);

    screen.lock().unwrap().status = result;
    dirty.store(true, Ordering::Release);

    Ok(())
}

#[derive(Default)]
pub struct SessionService {
    sessions: HashMap<u64, Session>,
}

impl SessionService {
    pub fn sync(&mut self, tabs: &TabStrip, size: PtySize) {
        let items = tabs.menu_items();

        self.sessions
            .retain(|id, _| items.iter().any(|(tab_id, _, _)| tab_id.0 == *id));

        for (id, _, _) in items {
            self.sessions
                .entry(id.0)
                .or_insert_with(|| Session::start(size))
                .resize(size);
        }
    }

    pub fn send(&self, id: TabId, bytes: &[u8]) {
        if let Some(session) = self.sessions.get(&id.0) {
            let _ = session.input.send(bytes.to_vec());
        }
    }

    pub fn mouse_protocol(
        &self,
        id: TabId,
    ) -> Option<(vt100::MouseProtocolMode, vt100::MouseProtocolEncoding)> {
        let session = self.sessions.get(&id.0)?;
        let screen = session.screen.lock().ok()?;
        let screen = screen.parser.screen();

        Some((
            screen.mouse_protocol_mode(),
            screen.mouse_protocol_encoding(),
        ))
    }

    pub fn cursor_position(&self, id: TabId) -> Option<(u16, u16)> {
        let session = self.sessions.get(&id.0)?;
        let screen = session.screen.lock().ok()?;

        Some(screen.parser.screen().cursor_position())
    }

    pub fn frame(&self, id: TabId) -> Option<Frame> {
        self.sessions.get(&id.0).map(Session::frame)
    }

    pub fn take_dirty(&self, id: TabId) -> bool {
        self.sessions
            .get(&id.0)
            .is_some_and(|session| session.dirty.swap(false, Ordering::AcqRel))
    }

    pub fn shutdown(&mut self) {
        self.sessions.clear();
    }
}
