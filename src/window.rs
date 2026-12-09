use std::sync::atomic::{AtomicI32, Ordering};
use windows::{
    core::w,
    Win32::{
        Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
            },
            Gdi::{
                BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, EndPaint, FillRect,
                InvalidateRect, LineTo, MoveToEx, ScreenToClient, SelectObject, PAINTSTRUCT,
                PS_SOLID,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::MARGINS,
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, GetClientRect, GetSystemMetrics, IsIconic,
                IsZoomed, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW,
                SetWindowPos, ShowWindow, CW_USEDEFAULT, HTCAPTION, HTCLIENT, HTCLOSE,
                HTMAXBUTTON, HTMINBUTTON, HTTOP, IDC_ARROW, NCCALCSIZE_PARAMS, SC_CLOSE,
                SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE, SM_CXPADDEDBORDER, SM_CYFRAME,
                SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOW,
                WINDOW_EX_STYLE, WM_CREATE, WM_DESTROY, WM_MOUSEMOVE, WM_NCACTIVATE, WM_NCCALCSIZE,
                WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSEMOVE, WM_PAINT, WM_SIZE,
                WM_SYSCOMMAND, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
            },
        },
    },
};

pub const TITLEBAR_HEIGHT: i32 = 36;
const CAPTION_BTN_WIDTH: i32 = 46;
const TOP_RESIZE_BORDER: i32 = 6;

static HOVERED_BUTTON: AtomicI32 = AtomicI32::new(0);

pub fn create_main_window() -> windows::core::Result<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("NwtMainWindowClass");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class_name,
            ..Default::default()
        };

        if RegisterClassExW(&wc) == 0 {
            return Err(windows::core::Error::from_win32());
        }

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            w!("Native Windows Terminal"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1024,
            640,
            None,
            None,
            hinstance,
            None,
        )?;

        let _ = ShowWindow(hwnd, SW_SHOW);
        Ok(hwnd)
    }
}

unsafe fn update_dwm_frame(hwnd: HWND) {
    unsafe {
        let dark_mode = BOOL(1);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const _ as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );

        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: if IsZoomed(hwnd).as_bool() { 0 } else { 1 },
            cyBottomHeight: 0,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

fn update_hovered_button(hwnd: HWND, new_hit: i32) {
    let tracked = match new_hit as u32 {
        HTMINBUTTON | HTMAXBUTTON | HTCLOSE => new_hit,
        _ => 0,
    };
    if HOVERED_BUTTON.swap(tracked, Ordering::Relaxed) != tracked {
        unsafe {
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_CREATE => {
                update_dwm_frame(hwnd);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                LRESULT(0)
            }

            WM_SIZE => {
                update_dwm_frame(hwnd);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_NCACTIVATE => {
                if IsIconic(hwnd).as_bool() {
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                } else {
                    LRESULT(1)
                }
            }

            WM_NCCALCSIZE => {
                if wparam.0 != 0 {
                    let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                    let original_top = params.rgrc[0].top;

                    let _ = DefWindowProcW(hwnd, WM_NCCALCSIZE, wparam, lparam);

                    if IsZoomed(hwnd).as_bool() {
                        let frame_y =
                            GetSystemMetrics(SM_CYFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
                        params.rgrc[0].top = original_top + frame_y;
                    } else {
                        params.rgrc[0].top = original_top;
                    }
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_NCHITTEST => {
                let default_hit = DefWindowProcW(hwnd, msg, wparam, lparam);
                if default_hit != LRESULT(HTCLIENT as isize) {
                    return default_hit;
                }

                let mut pt = POINT {
                    x: (lparam.0 & 0xFFFF) as i16 as i32,
                    y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
                };
                let _ = ScreenToClient(hwnd, &mut pt);

                let mut client_rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut client_rect);

                if !IsZoomed(hwnd).as_bool() && pt.y >= 0 && pt.y < TOP_RESIZE_BORDER {
                    return LRESULT(HTTOP as isize);
                }

                if pt.y >= 0 && pt.y < TITLEBAR_HEIGHT {
                    let right = client_rect.right;
                    if pt.x >= right - CAPTION_BTN_WIDTH {
                        return LRESULT(HTCLOSE as isize);
                    }
                    if pt.x >= right - CAPTION_BTN_WIDTH * 2 {
                        return LRESULT(HTMAXBUTTON as isize);
                    }
                    if pt.x >= right - CAPTION_BTN_WIDTH * 3 {
                        return LRESULT(HTMINBUTTON as isize);
                    }
                    return LRESULT(HTCAPTION as isize);
                }

                LRESULT(HTCLIENT as isize)
            }

            WM_NCMOUSEMOVE => {
                update_hovered_button(hwnd, wparam.0 as i32);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_MOUSEMOVE => {
                update_hovered_button(hwnd, 0);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_NCLBUTTONDOWN => match wparam.0 as u32 {
                HTMINBUTTON | HTMAXBUTTON | HTCLOSE => LRESULT(0),
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            },

            WM_NCLBUTTONUP => match wparam.0 as u32 {
                HTMINBUTTON => {
                    let _ =
                        PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
                    LRESULT(0)
                }
                HTMAXBUTTON => {
                    let cmd = if IsZoomed(hwnd).as_bool() {
                        SC_RESTORE
                    } else {
                        SC_MAXIMIZE
                    };
                    let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0));
                    LRESULT(0)
                }
                HTCLOSE => {
                    let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            },

            WM_PAINT => {
                paint_window(hwnd);
                LRESULT(0)
            }

            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }

            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe fn paint_window(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);

        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);

        // 1. 终端主客户区背景 (#121417)
        let body_brush = CreateSolidBrush(COLORREF(0x0017_1412));
        let body_rect = RECT {
            left: 0,
            top: TITLEBAR_HEIGHT,
            right: client.right,
            bottom: client.bottom,
        };
        FillRect(hdc, &body_rect, body_brush);
        let _ = DeleteObject(body_brush);

        // 2. 自定义标题栏背景 (#1E2126)
        let title_brush = CreateSolidBrush(COLORREF(0x0026_211E));
        let title_rect = RECT {
            left: 0,
            top: 0,
            right: client.right,
            bottom: TITLEBAR_HEIGHT,
        };
        FillRect(hdc, &title_rect, title_brush);
        let _ = DeleteObject(title_brush);

        // 3. 系统三按钮悬停背景与矢量图标
        let hovered = HOVERED_BUTTON.load(Ordering::Relaxed) as u32;
        let pen = CreatePen(PS_SOLID, 1, COLORREF(0x00E6_E6E6));
        let old_pen = SelectObject(hdc, pen);

        let buttons = [
            (1, HTCLOSE, COLORREF(0x0023_11E8)),     // Windows 红 (#E81123)
            (2, HTMAXBUTTON, COLORREF(0x003A_342F)), // 悬停灰 (#2F343A)
            (3, HTMINBUTTON, COLORREF(0x003A_342F)), // 悬停灰 (#2F343A)
        ];

        for (idx, hit_code, hover_color) in buttons {
            let r = RECT {
                left: client.right - CAPTION_BTN_WIDTH * idx,
                top: 0,
                right: client.right - CAPTION_BTN_WIDTH * (idx - 1),
                bottom: TITLEBAR_HEIGHT,
            };
            if hovered == hit_code {
                let hover_brush = CreateSolidBrush(hover_color);
                FillRect(hdc, &r, hover_brush);
                let _ = DeleteObject(hover_brush);
            }

            let cx = (r.left + r.right) / 2;
            let cy = (r.top + r.bottom) / 2;

            match hit_code {
                HTMINBUTTON => {
                    let _ = MoveToEx(hdc, cx - 5, cy, None);
                    let _ = LineTo(hdc, cx + 6, cy);
                }
                HTMAXBUTTON => {
                    let _ = MoveToEx(hdc, cx - 5, cy - 5, None);
                    let _ = LineTo(hdc, cx + 5, cy - 5);
                    let _ = LineTo(hdc, cx + 5, cy + 5);
                    let _ = LineTo(hdc, cx - 5, cy + 5);
                    let _ = LineTo(hdc, cx - 5, cy - 5);
                }
                HTCLOSE => {
                    let _ = MoveToEx(hdc, cx - 5, cy - 5, None);
                    let _ = LineTo(hdc, cx + 6, cy + 6);
                    let _ = MoveToEx(hdc, cx + 5, cy - 5, None);
                    let _ = LineTo(hdc, cx - 6, cy + 6);
                }
                _ => {}
            }
        }

        SelectObject(hdc, old_pen);
        let _ = DeleteObject(pen);

        let _ = EndPaint(hwnd, &ps);
    }
}