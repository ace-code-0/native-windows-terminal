use std::sync::{Mutex, OnceLock};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::LOGFONTW,
        UI::{
            Controls::Dialogs::{
                CF_FIXEDPITCHONLY, CF_INITTOLOGFONTSTRUCT, CF_LIMITSIZE, CF_SCREENFONTS,
                CHOOSEFONTW, ChooseFontW,
            },
            WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW},
        },
    },
    core::{HSTRING, w},
};

use crate::ui::Dpi;

#[derive(Clone)]
pub struct Settings {
    pub family: String,
    pub size_tenths: i32,
}

impl Settings {
    pub fn logical_pixels(&self) -> i32 {
        (self.size_tenths * 96 + 360) / 720
    }
}

static FONT: OnceLock<Mutex<Settings>> = OnceLock::new();

fn settings() -> &'static Mutex<Settings> {
    FONT.get_or_init(|| {
        let config = crate::config::current();
        Mutex::new(Settings {
            family: config.font_family.clone(),
            size_tenths: config.font_size_tenths,
        })
    })
}

pub fn current() -> Settings {
    settings().lock().unwrap().clone()
}

pub fn choose(hwnd: HWND, dpi: Dpi) -> bool {
    let current = current();
    let mut logical = LOGFONTW::default();
    logical.lfHeight = dpi.px(-current.logical_pixels());
    logical.lfWeight = 400;

    for (dst, src) in logical
        .lfFaceName
        .iter_mut()
        .take(31)
        .zip(current.family.encode_utf16())
    {
        *dst = src;
    }

    let mut dialog = CHOOSEFONTW {
        lStructSize: std::mem::size_of::<CHOOSEFONTW>() as u32,
        hwndOwner: hwnd,
        lpLogFont: &mut logical,
        iPointSize: current.size_tenths,
        Flags: CF_SCREENFONTS | CF_FIXEDPITCHONLY | CF_INITTOLOGFONTSTRUCT | CF_LIMITSIZE,
        nSizeMin: 6,
        nSizeMax: 72,
        ..Default::default()
    };

    if !unsafe { ChooseFontW(&mut dialog) }.as_bool() {
        return false;
    }

    let end = logical
        .lfFaceName
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(logical.lfFaceName.len());
    let family = String::from_utf16_lossy(&logical.lfFaceName[..end]);
    if family.is_empty() {
        return false;
    }

    let selected = Settings {
        family,
        size_tenths: dialog.iPointSize.clamp(60, 720),
    };

    if let Err(error) = crate::config::save_font(&selected.family, selected.size_tenths) {
        let message = HSTRING::from(format!("Font changed for this run only: {error}"));
        unsafe {
            let _ = MessageBoxW(hwnd, &message, w!("NWT"), MB_OK | MB_ICONWARNING);
        }
    }

    *settings().lock().unwrap() = selected;
    true
}
