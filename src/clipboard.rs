use std::ptr;
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        },
    },
    core::Result,
};

const CF_UNICODETEXT: u32 = 13;

struct Clipboard;

impl Clipboard {
    fn open(hwnd: HWND) -> Result<Self> {
        unsafe {
            OpenClipboard(hwnd)?;
        }
        Ok(Self)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

pub fn copy(hwnd: HWND, text: &str) -> Result<()> {
    let _clipboard = Clipboard::open(hwnd)?;

    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();

    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;

        let target = GlobalLock(memory) as *mut u16;

        if target.is_null() {
            let _ = GlobalFree(memory);
            return Err(windows::core::Error::from_win32());
        }

        ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());

        let _ = GlobalUnlock(memory);

        let result =
            EmptyClipboard().and_then(|_| SetClipboardData(CF_UNICODETEXT, HANDLE(memory.0)));

        match result {
            Ok(_) => Ok(()),
            Err(error) => {
                let _ = GlobalFree(memory);
                Err(error)
            }
        }
    }
}

pub fn paste(hwnd: HWND) -> Result<String> {
    let _clipboard = Clipboard::open(hwnd)?;

    unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT)?;
        let memory = HGLOBAL(handle.0);

        let length = GlobalSize(memory) / 2;
        let source = GlobalLock(memory) as *const u16;

        if source.is_null() {
            return Err(windows::core::Error::from_win32());
        }

        let wide = std::slice::from_raw_parts(source, length);

        let end = wide.iter().position(|&unit| unit == 0).unwrap_or(length);

        let text = String::from_utf16_lossy(&wide[..end]);

        let _ = GlobalUnlock(memory);

        Ok(text)
    }
}
