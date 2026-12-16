use crate::ui::Dpi;

use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{DeleteObject, GetObjectW, LOGFONTW},
    UI::Input::Ime::{
        CANDIDATEFORM, CFS_EXCLUDE, CFS_FORCE_POSITION, COMPOSITIONFORM, ImmGetContext,
        ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionFontW, ImmSetCompositionWindow,
    },
};

pub fn set_font(hwnd: HWND, dpi: Dpi) {
    unsafe {
        let context = ImmGetContext(hwnd);

        if context.0.is_null() {
            return;
        }

        let font = crate::terminal::font(dpi);
        let mut logical = LOGFONTW::default();

        if !font.0.is_null() {
            let size = std::mem::size_of::<LOGFONTW>() as i32;

            let copied = GetObjectW(font, size, Some((&mut logical as *mut LOGFONTW).cast()));

            if copied == size {
                let _ = ImmSetCompositionFontW(context, &mut logical);
            }

            let _ = DeleteObject(font);
        }

        let _ = ImmReleaseContext(hwnd, context);
    }
}

pub fn position(hwnd: HWND, x: i32, y: i32, width: i32, height: i32) {
    unsafe {
        let context = ImmGetContext(hwnd);

        if context.0.is_null() {
            return;
        }

        let composition = COMPOSITIONFORM {
            dwStyle: CFS_FORCE_POSITION,
            ptCurrentPos: POINT { x, y },
            rcArea: RECT::default(),
        };

        let _ = ImmSetCompositionWindow(context, &composition);

        let candidate = CANDIDATEFORM {
            dwIndex: 0,
            dwStyle: CFS_EXCLUDE,
            ptCurrentPos: POINT { x, y: y + height },
            rcArea: RECT {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            },
        };

        let _ = ImmSetCandidateWindow(context, &candidate);
        let _ = ImmReleaseContext(hwnd, context);
    }
}
