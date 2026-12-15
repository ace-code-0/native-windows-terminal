use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    UI::Input::Ime::{
        CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, ImmGetContext, ImmReleaseContext,
        ImmSetCandidateWindow, ImmSetCompositionWindow,
    },
};

pub fn position(hwnd: HWND, x: i32, y: i32, height: i32) {
    unsafe {
        let context = ImmGetContext(hwnd);

        if context.0.is_null() {
            return;
        }

        let composition = COMPOSITIONFORM {
            dwStyle: CFS_POINT,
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
                right: x + 2,
                bottom: y + height,
            },
        };

        let _ = ImmSetCandidateWindow(context, &candidate);

        let _ = ImmReleaseContext(hwnd, context);
    }
}
