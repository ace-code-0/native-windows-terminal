use crate::{
    session::SessionService,
    terminal::{self, TerminalMetrics},
};

const WM_MOUSELEAVE: u32 = 0x02A3;

use crate::tabs::{TabHit, TabStrip};
use crate::ui::Dpi;
use windows::{
    Win32::{
        Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
            },
            Gdi::{
                BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen,
                CreateSolidBrush, DeleteDC, DeleteObject, EndPaint, FillRect, InvalidateRect,
                LineTo, MoveToEx, PAINTSTRUCT, PS_SOLID, SRCCOPY, ScreenToClient, SelectObject,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::MARGINS,
            HiDpi::GetSystemMetricsForDpi,
            Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetClientRect,
                GetWindowLongPtrW, HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HTTOP,
                IDC_ARROW, IsIconic, IsZoomed, LoadCursorW, NCCALCSIZE_PARAMS, PostMessageW,
                PostQuitMessage, RegisterClassExW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE,
                SM_CXPADDEDBORDER, SM_CYFRAME, SW_SHOW, SWP_FRAMECHANGED, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ShowWindow,
                WINDOW_EX_STYLE, WM_CAPTURECHANGED, WM_CREATE, WM_DESTROY, WM_DPICHANGED,
                WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCACTIVATE,
                WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
                WM_NCMOUSEMOVE, WM_PAINT, WM_SIZE, WM_SYSCOMMAND, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
            },
        },
    },
    core::w,
};

pub const TITLEBAR_HEIGHT: i32 = 40;
const CAPTION_BTN_WIDTH: i32 = 46;
const TOP_RESIZE_BORDER: i32 = 6;

struct WindowState {
    hovered_caption_btn: u32,
    pressed_caption_btn: u32,
    pressed_tab_btn: TabHit,
    tab_strip: TabStrip,
    sessions: SessionService,
    pending_surrogate: Option<u16>,
    terminal_size: portable_pty::PtySize,
}

impl WindowState {
    fn new() -> Self {
        Self {
            hovered_caption_btn: 0,
            pressed_caption_btn: 0,
            pressed_tab_btn: TabHit::None,
            tab_strip: TabStrip::new(),
            sessions: SessionService::default(),
            pending_surrogate: None,
            terminal_size: portable_pty::PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            },
        }
    }
}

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
            1200,
            760,
            None,
            None,
            hinstance,
            None,
        )?;

        let _ = ShowWindow(hwnd, SW_SHOW);
        Ok(hwnd)
    }
}

unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut WindowState> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
        ptr.as_mut()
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

unsafe fn invalidate_titlebar(hwnd: HWND) {
    unsafe {
        let dpi = Dpi::for_window(hwnd);
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let title_rect = RECT {
            left: 0,
            top: 0,
            right: client.right,
            bottom: dpi.px(TITLEBAR_HEIGHT),
        };
        let _ = InvalidateRect(hwnd, Some(&title_rect), false);
    }
}

unsafe fn caption_hit(hwnd: HWND, lparam: LPARAM) -> u32 {
    unsafe {
        let dpi = Dpi::for_window(hwnd);
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

        let mut rect = RECT::default();

        if GetClientRect(hwnd, &mut rect).is_err() {
            return 0;
        }

        let top = if IsZoomed(hwnd).as_bool() {
            0
        } else {
            dpi.px(TOP_RESIZE_BORDER)
        };

        if x < 0 || x >= rect.right || y < top || y >= dpi.px(TITLEBAR_HEIGHT) {
            return 0;
        }

        match (rect.right - 1 - x) / dpi.px(CAPTION_BTN_WIDTH) {
            0 => HTCLOSE,
            1 => HTMAXBUTTON,
            2 => HTMINBUTTON,
            _ => 0,
        }
    }
}

unsafe fn show_tab_menu(hwnd: HWND) {
    use windows::{
        Win32::{
            Graphics::Gdi::ClientToScreen,
            UI::WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, MF_CHECKED, MF_STRING, MF_UNCHECKED,
                TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu,
            },
        },
        core::PCWSTR,
    };

    unsafe {
        let Some(state) = get_state(hwnd) else {
            return;
        };

        let items = state.tab_strip.menu_items();
        let rect = state.tab_strip.overflow_rect();

        let Ok(menu) = CreatePopupMenu() else {
            return;
        };

        for (idx, (_, title, active)) in items.iter().enumerate() {
            let label = format!("{}  {}", idx + 1, title.replace('&', "&&"));
            let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();

            let flags = MF_STRING | if *active { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(menu, flags, idx + 1, PCWSTR(wide.as_ptr()));
        }

        let mut point = POINT {
            x: rect.left,
            y: rect.bottom,
        };

        let _ = ClientToScreen(hwnd, &mut point);

        // No WindowState borrow across the modal menu loop.
        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            hwnd,
            None,
        )
        .0;

        let _ = DestroyMenu(menu);

        if selected > 0 {
            if let Some((id, _, _)) = items.get(selected as usize - 1) {
                if let Some(state) = get_state(hwnd) {
                    state.tab_strip.select_id(*id);
                    state.tab_strip.set_hovered(TabHit::None);
                }

                let _ = InvalidateRect(hwnd, None, false);
            }
        }
    }
}

unsafe fn track_tab_mouse_leave(hwnd: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    };

    unsafe {
        let mut event = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };

        let _ = TrackMouseEvent(&mut event);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let dpi = Dpi::for_window(hwnd);
        use windows::Win32::UI::WindowsAndMessaging::{
            KillTimer, SetTimer, WM_CHAR, WM_KEYDOWN, WM_TIMER,
        };

        match msg {
            WM_CREATE => {
                let state = Box::new(WindowState::new());
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

                let _ = SetTimer(hwnd, 1, 33, None);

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

            WM_ERASEBKGND => LRESULT(1),

            WM_DPICHANGED => {
                if let Some(state) = get_state(hwnd) {
                    state.pressed_tab_btn = TabHit::None;
                    state.tab_strip.finish_closing();
                }
                if let Some(state) = get_state(hwnd) {
                    state.tab_strip.end_drag();
                    state.tab_strip.set_hovered(TabHit::None);
                    state.pressed_caption_btn = 0;
                    state.hovered_caption_btn = 0;
                }

                if GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }

                let rect = *(lparam.0 as *const RECT);

                let _ = SetWindowPos(
                    hwnd,
                    None,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );

                update_dwm_frame(hwnd);
                let _ = InvalidateRect(hwnd, None, false);

                LRESULT(0)
            }

            windows::Win32::UI::WindowsAndMessaging::WM_GETMINMAXINFO => {
                use windows::Win32::UI::WindowsAndMessaging::MINMAXINFO;

                let result = DefWindowProcW(hwnd, msg, wparam, lparam);
                let info = &mut *(lparam.0 as *mut MINMAXINFO);

                info.ptMinTrackSize.x = info.ptMinTrackSize.x.max(Dpi::for_window(hwnd).px(300));

                result
            }

            WM_SIZE => {
                update_dwm_frame(hwnd);
                let _ = InvalidateRect(hwnd, None, false);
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
                        let frame_y = GetSystemMetricsForDpi(SM_CYFRAME, dpi.value())
                            + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi.value());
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

                if !IsZoomed(hwnd).as_bool() && pt.y >= 0 && pt.y < dpi.px(TOP_RESIZE_BORDER) {
                    return LRESULT(HTTOP as isize);
                }

                if pt.y >= 0 && pt.y < dpi.px(TITLEBAR_HEIGHT) {
                    let right = client_rect.right;
                    if pt.x >= right - dpi.px(CAPTION_BTN_WIDTH) {
                        return LRESULT(HTCLOSE as isize);
                    }
                    if pt.x >= right - dpi.px(CAPTION_BTN_WIDTH) * 2 {
                        return LRESULT(HTMAXBUTTON as isize);
                    }
                    if pt.x >= right - dpi.px(CAPTION_BTN_WIDTH) * 3 {
                        return LRESULT(HTMINBUTTON as isize);
                    }

                    if let Some(state) = get_state(hwnd) {
                        if state.tab_strip.hit_test(pt.x, pt.y) != TabHit::None {
                            return LRESULT(HTCLIENT as isize);
                        }
                    }

                    return LRESULT(HTCAPTION as isize);
                }

                LRESULT(HTCLIENT as isize)
            }

            WM_NCMOUSEMOVE => {
                if let Some(state) = get_state(hwnd) {
                    if state.tab_strip.finish_closing() {
                        invalidate_titlebar(hwnd);
                    }
                }
                if let Some(state) = get_state(hwnd) {
                    let tracked = match wparam.0 as u32 {
                        HTMINBUTTON | HTMAXBUTTON | HTCLOSE => wparam.0 as u32,
                        _ => 0,
                    };
                    let changed_caption = state.hovered_caption_btn != tracked;
                    state.hovered_caption_btn = tracked;
                    let changed_tab = state.tab_strip.set_hovered(TabHit::None);
                    if changed_caption || changed_tab {
                        invalidate_titlebar(hwnd);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_MOUSEMOVE => {
                let hit = caption_hit(hwnd, lparam);

                if let Some(state) = get_state(hwnd) {
                    if state.pressed_caption_btn != 0 {
                        let hovered = if hit == state.pressed_caption_btn {
                            hit
                        } else {
                            0
                        };

                        if state.hovered_caption_btn != hovered {
                            state.hovered_caption_btn = hovered;
                            invalidate_titlebar(hwnd);
                        }
                        return LRESULT(0);
                    }
                }
                if let Some(state) = get_state(hwnd) {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                    if state.tab_strip.is_dragging() {
                        if state.tab_strip.update_drag(x) {
                            invalidate_titlebar(hwnd);
                        }
                        return LRESULT(0);
                    }

                    let changed_caption = state.hovered_caption_btn != 0;
                    state.hovered_caption_btn = 0;

                    let hit = if y >= 0 && y < dpi.px(TITLEBAR_HEIGHT) {
                        state.tab_strip.hit_test(x, y)
                    } else {
                        TabHit::None
                    };
                    let relayout = hit == TabHit::None && state.tab_strip.finish_closing();

                    let changed_tab = state.tab_strip.set_hovered(hit) || relayout;

                    if changed_caption || changed_tab {
                        invalidate_titlebar(hwnd);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_LBUTTONDOWN => {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(hwnd);
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                if y >= dpi.px(TITLEBAR_HEIGHT) {
                    if let Some(state) = get_state(hwnd) {
                        if state.tab_strip.finish_closing() {
                            invalidate_titlebar(hwnd);
                        }
                    }
                }
                if let Some(state) = get_state(hwnd) {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    if y >= 0 && y < dpi.px(TITLEBAR_HEIGHT) {
                        match state.tab_strip.hit_test(x, y) {
                            TabHit::NewTab => {
                                state.pressed_tab_btn = TabHit::NewTab;
                                SetCapture(hwnd);
                                return LRESULT(0);
                            }
                            TabHit::Tab(idx) => {
                                state.tab_strip.select_tab(idx);
                                state.tab_strip.begin_drag(idx, x);
                                SetCapture(hwnd);
                                let _ = InvalidateRect(hwnd, None, false);
                                return LRESULT(0);
                            }
                            TabHit::CloseTab(idx) => {
                                state.pressed_tab_btn = TabHit::CloseTab(idx);
                                SetCapture(hwnd);
                                return LRESULT(0);
                            }
                            TabHit::Overflow => {
                                show_tab_menu(hwnd);
                                return LRESULT(0);
                            }
                            TabHit::None => {}
                        }
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_LBUTTONUP => {
                let button = get_state(hwnd)
                    .map(|state| std::mem::replace(&mut state.pressed_tab_btn, TabHit::None))
                    .unwrap_or(TabHit::None);

                if button != TabHit::None {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                    if let Some(state) = get_state(hwnd) {
                        let hit = state.tab_strip.hit_test(x, y);

                        if hit == button {
                            match button {
                                TabHit::NewTab => {
                                    state.tab_strip.add_default_tab();
                                }
                                TabHit::CloseTab(idx) => {
                                    state.tab_strip.close_tab(idx);
                                }
                                _ => {}
                            }

                            let hit = state.tab_strip.hit_test(x, y);
                            state.tab_strip.set_hovered(hit);
                        }
                    }

                    let _ = ReleaseCapture();
                    track_tab_mouse_leave(hwnd);
                    let _ = InvalidateRect(hwnd, None, false);

                    return LRESULT(0);
                }

                let pressed = get_state(hwnd)
                    .map(|state| std::mem::take(&mut state.pressed_caption_btn))
                    .unwrap_or(0);

                if pressed != 0 {
                    let hit = caption_hit(hwnd, lparam);

                    if let Some(state) = get_state(hwnd) {
                        state.hovered_caption_btn = hit;
                    }

                    let _ = ReleaseCapture();
                    invalidate_titlebar(hwnd);

                    if pressed == hit {
                        let cmd = match pressed {
                            HTMINBUTTON => SC_MINIMIZE,
                            HTMAXBUTTON => {
                                if IsZoomed(hwnd).as_bool() {
                                    SC_RESTORE
                                } else {
                                    SC_MAXIMIZE
                                }
                            }
                            HTCLOSE => SC_CLOSE,
                            _ => return LRESULT(0),
                        };

                        let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0));
                    }

                    return LRESULT(0);
                }
                if let Some(state) = get_state(hwnd) {
                    if state.tab_strip.end_drag() {
                        let _ = ReleaseCapture();
                        invalidate_titlebar(hwnd);
                        return LRESULT(0);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_CAPTURECHANGED => {
                if let Some(state) = get_state(hwnd) {
                    state.pressed_tab_btn = TabHit::None;
                }
                if let Some(state) = get_state(hwnd) {
                    if state.pressed_caption_btn != 0 {
                        state.pressed_caption_btn = 0;
                        state.hovered_caption_btn = 0;
                        invalidate_titlebar(hwnd);
                    }
                }
                if let Some(state) = get_state(hwnd) {
                    if state.tab_strip.end_drag() {
                        invalidate_titlebar(hwnd);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_NCLBUTTONDOWN => match wparam.0 as u32 {
                hit @ (HTMINBUTTON | HTMAXBUTTON | HTCLOSE) => {
                    if let Some(state) = get_state(hwnd) {
                        state.pressed_caption_btn = hit;
                        state.hovered_caption_btn = hit;
                    }

                    SetCapture(hwnd);

                    if GetCapture() != hwnd {
                        if let Some(state) = get_state(hwnd) {
                            state.pressed_caption_btn = 0;
                        }
                    }

                    invalidate_titlebar(hwnd);
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            },

            WM_NCLBUTTONUP => match wparam.0 as u32 {
                HTMINBUTTON | HTMAXBUTTON | HTCLOSE => LRESULT(0),
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            },

            WM_MOUSELEAVE => {
                if let Some(state) = get_state(hwnd) {
                    state.tab_strip.finish_closing();
                    state.tab_strip.set_hovered(TabHit::None);
                }

                invalidate_titlebar(hwnd);
                LRESULT(0)
            }

            WM_TIMER if wparam.0 == 1 => {
                let changed = if let Some(state) = get_state(hwnd) {
                    state.sessions.sync(&state.tab_strip, state.terminal_size);

                    state.sessions.take_dirty(state.tab_strip.active_tab().id)
                } else {
                    false
                };

                if changed {
                    let _ = InvalidateRect(hwnd, None, false);
                }

                LRESULT(0)
            }

            WM_CHAR => {
                if let Some(state) = get_state(hwnd) {
                    let unit = wparam.0 as u16;

                    let text = if (0xD800..=0xDBFF).contains(&unit) {
                        state.pending_surrogate = Some(unit);
                        None
                    } else if let Some(high) = state.pending_surrogate.take() {
                        Some(String::from_utf16_lossy(&[high, unit]))
                    } else {
                        Some(String::from_utf16_lossy(&[unit]))
                    };

                    if let Some(text) = text {
                        state
                            .sessions
                            .send(state.tab_strip.active_tab().id, text.as_bytes());
                    }
                }

                LRESULT(0)
            }

            WM_KEYDOWN => {
                let bytes: Option<&[u8]> = match wparam.0 {
                    0x25 => Some(b"\x1b[D"),  // Left
                    0x26 => Some(b"\x1b[A"),  // Up
                    0x27 => Some(b"\x1b[C"),  // Right
                    0x28 => Some(b"\x1b[B"),  // Down
                    0x24 => Some(b"\x1b[H"),  // Home
                    0x23 => Some(b"\x1b[F"),  // End
                    0x2E => Some(b"\x1b[3~"), // Delete
                    0x21 => Some(b"\x1b[5~"), // Page Up
                    0x22 => Some(b"\x1b[6~"), // Page Down
                    _ => None,
                };

                if let Some(bytes) = bytes {
                    if let Some(state) = get_state(hwnd) {
                        state.sessions.send(state.tab_strip.active_tab().id, bytes);
                    }

                    return LRESULT(0);
                }

                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_PAINT => {
                paint_window(hwnd);
                LRESULT(0)
            }

            WM_NCDESTROY => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_DESTROY => {
                let _ = KillTimer(hwnd, 1);

                if let Some(state) = get_state(hwnd) {
                    state.sessions.shutdown();
                }
                PostQuitMessage(0);
                LRESULT(0)
            }

            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe fn paint_window(hwnd: HWND) {
    unsafe {
        let dpi = Dpi::for_window(hwnd);
        let mut ps = PAINTSTRUCT::default();
        let screen_hdc = BeginPaint(hwnd, &mut ps);

        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let width = client.right.max(1);
        let height = client.bottom.max(1);

        // 离屏双缓冲：所有绘制先在内存位图中完成，最后一次性 BitBlt 上屏
        let hdc = CreateCompatibleDC(screen_hdc);
        let mem_bmp = CreateCompatibleBitmap(screen_hdc, width, height);
        let old_bmp = SelectObject(hdc, mem_bmp);

        // 1. 终端主客户区背景 (#121417)
        let body_brush = CreateSolidBrush(COLORREF(0x0017_1412));
        let body_rect = RECT {
            left: 0,
            top: dpi.px(TITLEBAR_HEIGHT),
            right: width,
            bottom: height,
        };
        FillRect(hdc, &body_rect, body_brush);
        let _ = DeleteObject(body_brush);

        // 2. 自定义标题栏背景 (#1E2126)
        let title_brush = CreateSolidBrush(COLORREF(0x0026_211E));
        let title_rect = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: dpi.px(TITLEBAR_HEIGHT),
        };
        FillRect(hdc, &title_rect, title_brush);
        let _ = DeleteObject(title_brush);

        // 3. 布局并绘制标签页条 + 主区域调试状态文本
        let caption_left = width - dpi.px(CAPTION_BTN_WIDTH) * 3;
        if let Some(state) = get_state(hwnd) {
            state
                .tab_strip
                .layout(hdc, caption_left, dpi.px(TITLEBAR_HEIGHT), dpi);
            state.tab_strip.paint(hdc);

            let metrics = TerminalMetrics::measure(hdc, dpi);

            state.terminal_size = metrics.size(body_rect);

            state.sessions.sync(&state.tab_strip, state.terminal_size);

            let id = state.tab_strip.active_tab().id;

            if let Some(frame) = state.sessions.frame(id) {
                terminal::paint(hdc, body_rect, dpi, &metrics, &frame);
            }
        }

        // 4. 系统三按钮悬停背景与矢量图标
        let hovered = get_state(hwnd).map(|s| s.hovered_caption_btn).unwrap_or(0);
        let pen = CreatePen(PS_SOLID, dpi.px(1), COLORREF(0x00E6_E6E6));
        let old_pen = SelectObject(hdc, pen);

        let buttons = [
            (1, HTCLOSE, COLORREF(0x0023_11E8)),
            (2, HTMAXBUTTON, COLORREF(0x003A_342F)),
            (3, HTMINBUTTON, COLORREF(0x003A_342F)),
        ];

        for (idx, hit_code, hover_color) in buttons {
            let r = RECT {
                left: width - dpi.px(CAPTION_BTN_WIDTH) * idx,
                top: 0,
                right: width - dpi.px(CAPTION_BTN_WIDTH) * (idx - 1),
                bottom: dpi.px(TITLEBAR_HEIGHT),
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
                    let _ = MoveToEx(hdc, cx - dpi.px(6), cy, None);
                    let _ = LineTo(hdc, cx + dpi.px(7), cy);
                }
                HTMAXBUTTON => {
                    let _ = MoveToEx(hdc, cx - dpi.px(6), cy - dpi.px(6), None);
                    let _ = LineTo(hdc, cx + dpi.px(6), cy - dpi.px(6));
                    let _ = LineTo(hdc, cx + dpi.px(6), cy + dpi.px(6));
                    let _ = LineTo(hdc, cx - dpi.px(6), cy + dpi.px(6));
                    let _ = LineTo(hdc, cx - dpi.px(6), cy - dpi.px(6));
                }
                HTCLOSE => {
                    let _ = MoveToEx(hdc, cx - dpi.px(6), cy - dpi.px(6), None);
                    let _ = LineTo(hdc, cx + dpi.px(7), cy + dpi.px(7));
                    let _ = MoveToEx(hdc, cx + dpi.px(6), cy - dpi.px(6), None);
                    let _ = LineTo(hdc, cx - dpi.px(7), cy + dpi.px(7));
                }
                _ => {}
            }
        }

        SelectObject(hdc, old_pen);
        let _ = DeleteObject(pen);

        // 整帧一次性拷贝上屏并释放内存位图
        let _ = BitBlt(screen_hdc, 0, 0, width, height, hdc, 0, 0, SRCCOPY);
        SelectObject(hdc, old_bmp);
        let _ = DeleteObject(mem_bmp);
        let _ = DeleteDC(hdc);

        let _ = EndPaint(hwnd, &ps);
    }
}
