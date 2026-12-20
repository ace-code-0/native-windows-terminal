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
            parser: vt100::Parser::new(size.rows, size.cols, 10_000),
            status: "Starting PowerShell 7...".into(),
        }));

        let dirty = Arc::new(AtomicBool::new(true));

        let (input, input_rx) = mpsc::channel();
        let (control, control_rx) = mpsc::channel();

        let response_input = input.clone();
        let shared = Arc::clone(&screen);
        let changed = Arc::clone(&dirty);

        thread::spawn(move || {
            if let Err(error) = run_session(
                size,
                input_rx,
                control_rx,
                response_input,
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
                        .map(|col| terminal.cell(row, col).cloned().unwrap_or_default())
                        .collect()
                })
                .collect(),
            cursor: if screen.status.is_empty()
                && !terminal.hide_cursor()
                && terminal.scrollback() == 0
            {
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
    response_input: Sender<Vec<u8>>,
    screen: Arc<Mutex<Screen>>,
    dirty: Arc<AtomicBool>,
) -> Result<(), Box<dyn std::error::Error>> {
    let pty = native_pty_system().openpty(size)?;

    let mut reader = pty.master.try_clone_reader()?;
    let mut writer = pty.master.take_writer()?;

    let output_screen = Arc::clone(&screen);
    let output_dirty = Arc::clone(&dirty);

    // Output must remain drained independently of process control.
    thread::spawn(move || {
        let mut buffer = [0u8; 8192];

        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => {
                    let responses = {
                        let mut screen = output_screen.lock().unwrap();

                        screen.parser.process(&buffer[..count]);
                        screen.parser.take_responses()
                    };

                    if !responses.is_empty() {
                        let _ = response_input.send(responses);
                    }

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

    let command = CommandBuilder::new("pwsh.exe");

    let mut child = pty.slave.spawn_command(command)?;
    drop(pty.slave);

    screen.lock().unwrap().status.clear();
    dirty.store(true, Ordering::Release);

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
            if let Ok(mut screen) = session.screen.lock() {
                if screen.parser.screen().scrollback() > 0 {
                    screen.parser.set_scrollback(0);
                    session.dirty.store(true, Ordering::Release);
                }
            }

            let _ = session.input.send(bytes.to_vec());
        }
    }

    pub fn scroll(&self, id: TabId, lines: i32) -> bool {
        let Some(session) = self.sessions.get(&id.0) else {
            return false;
        };

        let Ok(mut screen) = session.screen.lock() else {
            return false;
        };

        if screen.parser.screen().alternate_screen() {
            return false;
        }

        let before = screen.parser.screen().scrollback();

        let requested = if lines >= 0 {
            before.saturating_add(lines as usize)
        } else {
            before.saturating_sub(lines.unsigned_abs() as usize)
        };

        screen.parser.set_scrollback(requested);

        let changed = screen.parser.screen().scrollback() != before;

        if changed {
            session.dirty.store(true, Ordering::Release);
        }

        changed
    }

    pub fn scroll_info(&self, id: TabId) -> Option<crate::scrollbar::Info> {
        let session = self.sessions.get(&id.0)?;
        let screen = session.screen.lock().ok()?;
        let terminal = screen.parser.screen();

        if terminal.alternate_screen() {
            return None;
        }

        Some(crate::scrollbar::Info {
            history: terminal.history_len(),
            offset: terminal.scrollback(),
            rows: usize::from(terminal.size().0),
        })
    }

    pub fn set_scroll_offset(&self, id: TabId, offset: usize) {
        if let Some(session) = self.sessions.get(&id.0) {
            if let Ok(mut screen) = session.screen.lock() {
                if !screen.parser.screen().alternate_screen() {
                    screen.parser.set_scrollback(offset);
                    session.dirty.store(true, Ordering::Release);
                }
            }
        }
    }

    pub fn application_cursor(&self, id: TabId) -> bool {
        self.sessions
            .get(&id.0)
            .and_then(|session| session.screen.lock().ok())
            .is_some_and(|screen| screen.parser.screen().application_cursor())
    }

    pub fn paste(&self, id: TabId, text: &str) {
        let bracketed = self
            .sessions
            .get(&id.0)
            .and_then(|session| session.screen.lock().ok())
            .is_some_and(|screen| screen.parser.screen().bracketed_paste());

        let bytes = crate::keyboard::encode_paste(text, bracketed);

        self.send(id, &bytes);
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

#[cfg(test)]
mod scrollback_tests {
    #[test]
    fn history_beyond_viewport_height() {
        let mut parser = vt100::Parser::new(4, 20, 100);

        for i in 0..40 {
            parser.process(format!("line {i}\r\n").as_bytes());
        }

        parser.set_scrollback(30);

        assert!(parser.screen().scrollback() > 4);
        assert!(parser.screen().cell(0, 0).is_some());
    }

    #[test]
    fn vertical_resize_preserves_shell_history() {
        let mut parser = vt100::Parser::new(4, 20, 100);

        parser.process(b"one\r\ntwo\r\nthree\r\nfour");

        parser.set_size(2, 20);

        assert!(parser.screen().contents().contains("four"));

        parser.set_scrollback(2);

        assert!(parser.screen().contents().contains("one"));

        parser.set_scrollback(0);
        parser.set_size(4, 20);

        let contents = parser.screen().contents();

        assert!(contents.contains("one"));
        assert!(contents.contains("four"));
    }

    #[test]
    fn alternate_screen_has_no_history() {
        let mut parser = vt100::Parser::new(4, 20, 100);

        parser.process(b"\x1b[?1049h");

        for _ in 0..20 {
            parser.process(b"alternate\r\n");
        }

        parser.set_scrollback(100);

        assert_eq!(parser.screen().scrollback(), 0);
    }
}

#[cfg(test)]
mod reflow_tests {
    #[test]
    fn ascii_reflow_round_trip() {
        let mut parser = vt100::Parser::new(8, 12, 100);

        let original = "abcdefghijklmnopqrstuv";

        parser.process(original.as_bytes());

        parser.set_size(8, 5);
        parser.set_size(8, 32);

        assert!(parser.screen().contents().contains(original));
    }

    #[test]
    fn wide_character_reflow_round_trip() {
        let mut parser = vt100::Parser::new(8, 12, 100);

        let original = "ab中文cd";

        parser.process(original.as_bytes());

        parser.set_size(8, 3);
        parser.set_size(8, 20);

        assert!(parser.screen().contents().contains(original));
    }

    #[test]
    fn alternate_screen_stays_fixed_grid() {
        let mut parser = vt100::Parser::new(8, 20, 100);

        parser.process(b"\x1b[?1049h");

        parser.process(b"abcdefghijklmnop");

        parser.set_size(8, 8);

        assert!(parser.screen().alternate_screen());
        assert_eq!(parser.screen().history_len(), 0);
    }
}

#[cfg(test)]
mod protocol_tests {
    #[test]
    fn erase_history_but_not_live_screen() {
        let mut parser = vt100::Parser::new(4, 20, 100);

        for _ in 0..20 {
            parser.process(b"history\r\n");
        }

        assert!(parser.screen().history_len() > 0);

        parser.process(b"\x1b[2J");

        assert!(parser.screen().history_len() > 0);

        parser.process(b"\x1b[Hlive\x1b[3J");

        assert_eq!(parser.screen().history_len(), 0);
        assert!(parser.screen().contents().contains("live"));
    }

    #[test]
    fn cursor_and_status_reports() {
        let mut parser = vt100::Parser::new(24, 80, 100);

        parser.process(b"\x1b[2;5H\x1b[6n\x1b[5n");

        assert_eq!(parser.take_responses(), b"\x1b[2;5R\x1b[0n".to_vec());
    }

    #[test]
    fn fragmented_query() {
        let mut parser = vt100::Parser::new(24, 80, 100);

        parser.process(b"\x1b[");

        assert!(parser.take_responses().is_empty());

        parser.process(b"6n");

        assert_eq!(parser.take_responses(), b"\x1b[1;1R".to_vec());
    }

    #[test]
    fn terminal_size_report() {
        let mut parser = vt100::Parser::new(30, 100, 100);

        parser.process(b"\x1b[18t");

        assert_eq!(parser.take_responses(), b"\x1b[8;30;100t".to_vec());
    }
}
