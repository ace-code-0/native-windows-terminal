// src/main.rs
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod clipboard;
mod config;
mod font;
mod ime;
mod notification;
mod selection;

mod keyboard;
mod mouse;
mod navigator;
mod scrollbar;
mod session;
mod tabs;
mod terminal;
mod ui;
mod window;

use windows::Win32::UI::{
    HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
    WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage},
};

fn main() -> windows::core::Result<()> {
    std::panic::set_hook(Box::new(|info| {
        use std::io::Write;

        let path = std::env::temp_dir().join("nwt-panic.log");

        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(
                file,
                "{info}\n{}",
                std::backtrace::Backtrace::force_capture()
            );
        }
    }));

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let _hwnd = window::create_main_window()?;

    unsafe {
        let mut msg = MSG::default();
        loop {
            let result = GetMessageW(&mut msg, None, 0, 0);

            if result.0 == -1 {
                session::finish_shutdown();
                return Err(windows::core::Error::from_win32());
            }

            if result.0 == 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    session::finish_shutdown();
    Ok(())
}
