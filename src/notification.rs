use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
                NIM_MODIFY, NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT, NIN_BALLOONUSERCLICK,
                NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                FLASHW_TRAY, FLASHWINFO, FlashWindowEx, GetForegroundWindow, LoadIconW,
                SetForegroundWindow,
            },
        },
    },
    core::PCWSTR,
};

pub const MESSAGE: u32 = 0x8000 + 17;

fn wide<const N: usize>(text: &str) -> [u16; N] {
    let mut output = [0; N];
    let mut used = 0;
    for ch in text.chars() {
        let mut storage = [0; 2];
        let units = ch.encode_utf16(&mut storage);
        if used + units.len() >= N {
            break;
        }
        output[used..used + units.len()].copy_from_slice(units);
        used += units.len();
    }
    output
}

pub fn show(hwnd: HWND, message: &str) {
    unsafe {
        let icon = GetModuleHandleW(None)
            .ok()
            .and_then(|module| LoadIconW(module, PCWSTR(101usize as *const u16)).ok())
            .unwrap_or_default();

        let data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_INFO | NIF_MESSAGE,
            uCallbackMessage: MESSAGE,
            hIcon: icon,
            szTip: wide("NWT"),
            szInfoTitle: wide("NWT"),
            szInfo: wide(message),
            dwInfoFlags: NIIF_INFO,
            ..Default::default()
        };

        if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
        }
    }
}

pub fn remove(hwnd: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

pub fn callback(hwnd: HWND, event: u32) {
    if event == NIN_BALLOONUSERCLICK {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
    }
    if matches!(
        event,
        NIN_BALLOONHIDE | NIN_BALLOONTIMEOUT | NIN_BALLOONUSERCLICK
    ) {
        remove(hwnd);
    }
}

pub fn flash(hwnd: HWND) {
    unsafe {
        if GetForegroundWindow() != hwnd {
            let info = FLASHWINFO {
                cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                hwnd,
                dwFlags: FLASHW_TRAY,
                uCount: 3,
                dwTimeout: 0,
            };
            let _ = FlashWindowEx(&info);
        }
    }
}
