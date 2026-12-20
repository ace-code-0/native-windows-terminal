use crate::navigator::{Action as NavAction, Navigator};
use crate::{clipboard, selection::Selection};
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
    navigator_press: Option<POINT>,
    navigator: Navigator,
    tab_strip: TabStrip,
    sessions: SessionService,
    selection: Option<Selection>,
    selecting: bool,
    terminal_mouse: Option<crate::mouse::Capture>,
    scrollbar_drag: Option<i32>,
    frame_zoomed: bool,
    terminal_metrics: Option<TerminalMetrics>,
    pending_surrogate: Option<u16>,
    terminal_size: portable_pty::PtySize,
}

impl WindowState {
    fn new() -> Self {
        Self {
            hovered_caption_btn: 0,
            pressed_caption_btn: 0,
            pressed_tab_btn: TabHit::None,
            navigator_press: None,
            navigator: Navigator::default(),
            tab_strip: TabStrip::new(),
            sessions: SessionService::default(),
            selection: None,
            selecting: false,
            terminal_mouse: None,
            scrollbar_drag: None,
            frame_zoomed: false,
            terminal_metrics: None,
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
        let icon = windows::Win32::UI::WindowsAndMessaging::LoadIconW(
            hinstance,
            windows::core::PCWSTR(101usize as *const u16),
        )
        .unwrap_or_default();

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: icon,
            hIconSm: icon,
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

unsafe fn close_id_or_window(hwnd: HWND, state: &mut WindowState, id: crate::tabs::TabId) {
    unsafe {
        if state.tab_strip.len() == 1 && state.tab_strip.active_tab().id == id {
            let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
        } else {
            state.tab_strip.close_id(id);
        }
    }
}

unsafe fn show_context(hwnd: HWND, x: i32, action: NavAction) {
    unsafe {
        if let Some(state) = get_state(hwnd) {
            state.navigator.open_context(x, action);
        }
        let _ = InvalidateRect(hwnd, None, false);
    }
}

unsafe fn show_tab_menu(hwnd: HWND) {
    unsafe {
        if let Some(state) = get_state(hwnd) {
            state.navigator.toggle(&state.tab_strip);
        }
        let _ = InvalidateRect(hwnd, None, false);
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

fn terminal_cell(state: &WindowState, lparam: LPARAM, dpi: Dpi) -> Option<(u16, u16)> {
    let metrics = state.terminal_metrics?;

    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

    let col = (x - metrics.padding).max(0) / metrics.cell_width;

    let row = (y - dpi.px(TITLEBAR_HEIGHT) - metrics.padding).max(0) / metrics.cell_height;

    Some((
        row.min(i32::from(state.terminal_size.rows.saturating_sub(1))) as u16,
        col.min(i32::from(state.terminal_size.cols.saturating_sub(1))) as u16,
    ))
}

unsafe fn copy_selection(hwnd: HWND) -> bool {
    unsafe {
        let text = get_state(hwnd).and_then(|state| {
            let selection = state.selection?;
            let id = state.tab_strip.active_tab().id;

            if selection.tab != id.0 {
                return None;
            }

            let frame = state.sessions.frame(id)?;
            let text = selection.text(&frame);

            if text.is_empty() { None } else { Some(text) }
        });

        let Some(text) = text else {
            return false;
        };

        if clipboard::copy(hwnd, &text).is_ok() {
            if let Some(state) = get_state(hwnd) {
                state.selection = None;
            }

            let _ = InvalidateRect(hwnd, None, false);
        }

        true
    }
}

unsafe fn paste_clipboard(hwnd: HWND) {
    unsafe {
        let Ok(text) = clipboard::paste(hwnd) else {
            return;
        };

        if let Some(state) = get_state(hwnd) {
            state.selection = None;

            state.sessions.paste(state.tab_strip.active_tab().id, &text);
        }

        let _ = InvalidateRect(hwnd, None, false);
    }
}
unsafe fn update_ime_position(hwnd: HWND) {
    unsafe {
        let position = get_state(hwnd).and_then(|state| {
            let metrics = state.terminal_metrics?;
            let id = state.tab_strip.active_tab().id;

            let (row, col) = state.sessions.cursor_position(id)?;

            let dpi = Dpi::for_window(hwnd);

            Some((
                metrics.padding + i32::from(col) * metrics.cell_width,
                dpi.px(TITLEBAR_HEIGHT) + metrics.padding + i32::from(row) * metrics.cell_height,
                metrics.cell_width,
                metrics.cell_height,
            ))
        });

        if let Some((x, y, width, height)) = position {
            crate::ime::position(hwnd, x, y, width, height);
        }
    }
}

fn send_mouse(
    state: &WindowState,
    id: crate::tabs::TabId,
    event: crate::mouse::Event,
    cell: (u16, u16),
    modifiers: u8,
) -> bool {
    let Some((mode, encoding)) = state.sessions.mouse_protocol(id) else {
        return false;
    };

    let Some(bytes) = crate::mouse::encode(mode, encoding, event, cell, modifiers) else {
        return false;
    };

    state.sessions.send(id, &bytes);
    true
}

unsafe fn route_terminal_mouse(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    dpi: Dpi,
) -> bool {
    use crate::mouse::{Capture, Event};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus};

    // Standard Win32 mouse messages.
    let event = match msg {
        0x0201 => Event::Press(0),
        0x0202 => Event::Release(0),
        0x0204 => Event::Press(2),
        0x0205 => Event::Release(2),
        0x0207 => Event::Press(1),
        0x0208 => Event::Release(1),
        0x0200 => Event::Move(None),

        0x020A => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            if delta == 0 {
                return false;
            }
            Event::Wheel(delta > 0)
        }

        _ => return false,
    };

    unsafe {
        let shift = GetKeyState(0x10) < 0;
        let ctrl = GetKeyState(0x11) < 0;
        let alt = GetKeyState(0x12) < 0;

        let modifiers =
            (if shift { 4 } else { 0 }) | (if alt { 8 } else { 0 }) | (if ctrl { 16 } else { 0 });

        let mut point = POINT {
            x: (lparam.0 & 0xFFFF) as i16 as i32,
            y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
        };

        if msg == 0x020A {
            let _ = ScreenToClient(hwnd, &mut point);
        }

        let packed = u32::from(point.x as u16) | (u32::from(point.y as u16) << 16);

        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);

        let mut begin_capture = false;
        let mut end_capture = false;

        let handled = {
            let Some(state) = get_state(hwnd) else {
                return false;
            };

            if let Some(mut capture) = state.terminal_mouse {
                let cell =
                    terminal_cell(state, LPARAM(packed as isize), dpi).unwrap_or(capture.cell);

                match event {
                    Event::Move(_) => {
                        if cell != capture.cell {
                            send_mouse(
                                state,
                                capture.id,
                                Event::Move(Some(capture.button)),
                                cell,
                                modifiers,
                            );

                            capture.cell = cell;
                            state.terminal_mouse = Some(capture);
                        }

                        true
                    }

                    Event::Release(button) if button == capture.button => {
                        send_mouse(state, capture.id, event, cell, modifiers);

                        state.terminal_mouse = None;
                        end_capture = true;
                        true
                    }

                    Event::Wheel(_) => {
                        send_mouse(state, capture.id, event, cell, modifiers);
                        true
                    }

                    _ => true,
                }
            } else {
                // Preserve native chrome interactions and Shift-selection.
                if shift
                    || state.selecting
                    || state.tab_strip.is_dragging()
                    || GetCapture() == hwnd
                    || point.y < dpi.px(TITLEBAR_HEIGHT)
                    || point.y >= client.bottom
                    || point.x < 0
                    || point.x >= client.right
                    || state
                        .navigator
                        .hit(&state.tab_strip, client, dpi, point.x, point.y)
                        .is_some()
                {
                    return false;
                }

                let Some(cell) = terminal_cell(state, LPARAM(packed as isize), dpi) else {
                    return false;
                };

                let id = state.tab_strip.active_tab().id;

                match event {
                    Event::Press(button) => {
                        if send_mouse(state, id, event, cell, modifiers) {
                            state.selection = None;
                            state.navigator.close();
                            state.tab_strip.finish_closing();

                            state.terminal_mouse = Some(Capture { id, button, cell });

                            begin_capture = true;
                            true
                        } else {
                            false
                        }
                    }

                    Event::Move(_) => {
                        send_mouse(state, id, event, cell, modifiers);

                        // Still allow native hover bookkeeping.
                        false
                    }

                    Event::Wheel(_) => {
                        let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;

                        let steps = (delta.abs() / 120).max(1);

                        let mut sent = false;
                        for _ in 0..steps {
                            sent |= send_mouse(state, id, event, cell, modifiers);
                        }
                        sent
                    }

                    Event::Release(_) => false,
                }
            }
        };

        if begin_capture {
            let _ = SetFocus(hwnd);
            SetCapture(hwnd);
            let _ = InvalidateRect(hwnd, None, false);

            if GetCapture() != hwnd {
                if let Some(state) = get_state(hwnd) {
                    if let Some(capture) = state.terminal_mouse.take() {
                        send_mouse(
                            state,
                            capture.id,
                            Event::Release(capture.button),
                            capture.cell,
                            modifiers,
                        );
                    }
                }
            }
        }

        if end_capture {
            let _ = ReleaseCapture();
        }

        handled
    }
}

unsafe fn route_scrollbar(hwnd: HWND, msg: u32, lparam: LPARAM, dpi: Dpi) -> bool {
    if !matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE) {
        return false;
    }

    unsafe {
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);

        let mut begin = false;
        let mut end = false;

        let handled = {
            let Some(state) = get_state(hwnd) else {
                return false;
            };

            let id = state.tab_strip.active_tab().id;

            let geometry = state
                .sessions
                .scroll_info(id)
                .and_then(|info| crate::scrollbar::Geometry::new(client, dpi, info));

            if let Some(grab) = state.scrollbar_drag {
                if let Some(geometry) = geometry {
                    state
                        .sessions
                        .set_scroll_offset(id, geometry.offset_at(y, grab));
                }

                if msg == WM_LBUTTONUP {
                    state.scrollbar_drag = None;
                    end = true;
                }

                true
            } else if msg == WM_LBUTTONDOWN
                && GetCapture() != hwnd
                && state.terminal_mouse.is_none()
                && state
                    .navigator
                    .hit(&state.tab_strip, client, dpi, x, y)
                    .is_none()
            {
                if let Some(geometry) = geometry {
                    if geometry.contains(x, y) {
                        let grab = geometry.grab(y);

                        state.selection = None;
                        state.scrollbar_drag = Some(grab);

                        state
                            .sessions
                            .set_scroll_offset(id, geometry.offset_at(y, grab));

                        begin = true;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            }
        };

        if begin {
            SetCapture(hwnd);

            if GetCapture() != hwnd {
                if let Some(state) = get_state(hwnd) {
                    state.scrollbar_drag = None;
                }
            }
        }

        if end {
            let _ = ReleaseCapture();
        }

        if handled {
            let _ = InvalidateRect(hwnd, None, false);
        }

        handled
    }
}

fn key_modifiers() -> crate::keyboard::Modifiers {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;

    unsafe {
        crate::keyboard::Modifiers {
            shift: GetKeyState(0x10) < 0,
            ctrl: GetKeyState(0x11) < 0,
            alt: GetKeyState(0x12) < 0,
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
        let dpi = Dpi::for_window(hwnd);
        use windows::Win32::UI::WindowsAndMessaging::{
            KillTimer, SetTimer, WM_CHAR, WM_KEYDOWN, WM_TIMER,
        };

        if route_scrollbar(hwnd, msg, lparam, dpi) {
            return LRESULT(0);
        }

        if route_terminal_mouse(hwnd, msg, wparam, lparam, dpi) {
            return LRESULT(0);
        }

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
                    state.navigator_press = None;
                }

                if let Some(state) = get_state(hwnd) {
                    state.selecting = false;
                    state.selection = None;
                    state.terminal_metrics = None;
                }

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
                let zoomed = IsZoomed(hwnd).as_bool();

                let (frame_changed, was_selecting) = if let Some(state) = get_state(hwnd) {
                    let changed = state.frame_zoomed != zoomed;

                    state.frame_zoomed = zoomed;
                    state.selection = None;
                    state.terminal_metrics = None;
                    state.tab_strip.finish_closing();

                    let selecting = std::mem::take(&mut state.selecting);

                    (changed, selecting)
                } else {
                    (false, false)
                };

                if was_selecting && GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }

                if frame_changed {
                    update_dwm_frame(hwnd);
                }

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
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                if let Some(state) = get_state(hwnd) {
                    let hover = state.navigator.hit(&state.tab_strip, client, dpi, x, y);

                    if hover != state.navigator.hovered {
                        state.navigator.hovered = hover;
                        let _ = InvalidateRect(hwnd, None, false);
                    }

                    if state.navigator.pressed.is_some() {
                        return LRESULT(0);
                    }
                }
                let navigator = get_state(hwnd).and_then(|state| state.navigator_press);

                if let Some(origin) = navigator {
                    use windows::Win32::UI::WindowsAndMessaging::{
                        GetCursorPos, SM_CXDRAG, SM_CYDRAG,
                    };

                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                    let dx = GetSystemMetricsForDpi(SM_CXDRAG, dpi.value()).max(1);

                    let dy = GetSystemMetricsForDpi(SM_CYDRAG, dpi.value()).max(1);

                    if (x - origin.x).abs() >= dx || (y - origin.y).abs() >= dy {
                        if let Some(state) = get_state(hwnd) {
                            state.navigator_press = None;
                            state.tab_strip.finish_closing();
                            state.tab_strip.set_hovered(TabHit::None);
                        }

                        let _ = ReleaseCapture();
                        invalidate_titlebar(hwnd);

                        let mut point = POINT::default();

                        if GetCursorPos(&mut point).is_ok() {
                            let packed =
                                u32::from(point.x as u16) | (u32::from(point.y as u16) << 16);

                            return DefWindowProcW(
                                hwnd,
                                WM_NCLBUTTONDOWN,
                                WPARAM(HTCAPTION as usize),
                                LPARAM(packed as isize),
                            );
                        }
                    }

                    return LRESULT(0);
                }

                if let Some(state) = get_state(hwnd) {
                    if state.selecting {
                        if let Some(cell) = terminal_cell(state, lparam, dpi) {
                            if let Some(selection) = &mut state.selection {
                                selection.end = cell;
                            }
                        }

                        let _ = InvalidateRect(hwnd, None, false);
                        return LRESULT(0);
                    }
                }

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
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                let captured = if let Some(state) = get_state(hwnd) {
                    if let Some(action) = state.navigator.hit(&state.tab_strip, client, dpi, x, y) {
                        state.navigator.pressed = Some(action);
                        true
                    } else {
                        if state.navigator.open
                            && state.tab_strip.hit_test(x, y) != TabHit::Overflow
                        {
                            state.navigator.close();
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        false
                    }
                } else {
                    false
                };

                if captured {
                    SetCapture(hwnd);
                    return LRESULT(0);
                }
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                if y >= dpi.px(TITLEBAR_HEIGHT) {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(hwnd);

                    if let Some(state) = get_state(hwnd) {
                        state.tab_strip.finish_closing();

                        if let Some(cell) = terminal_cell(state, lparam, dpi) {
                            state.selection = Some(Selection {
                                tab: state.tab_strip.active_tab().id.0,
                                anchor: cell,
                                end: cell,
                            });

                            state.selecting = true;
                        }
                    }

                    SetCapture(hwnd);
                    let _ = InvalidateRect(hwnd, None, false);

                    return LRESULT(0);
                }

                if let Some(state) = get_state(hwnd) {
                    state.selection = None;
                }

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
                                state.tab_strip.hold_closing(std::time::Instant::now());
                                state.pressed_tab_btn = TabHit::CloseTab(idx);
                                SetCapture(hwnd);
                                return LRESULT(0);
                            }
                            TabHit::Overflow => {
                                state.navigator_press = Some(POINT { x, y });
                                SetCapture(hwnd);

                                if GetCapture() != hwnd {
                                    if let Some(state) = get_state(hwnd) {
                                        state.navigator_press = None;
                                    }
                                }

                                return LRESULT(0);
                            }
                            TabHit::None => {}
                        }
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_LBUTTONUP => {
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                let mut choose_font = false;
                let handled = if let Some(state) = get_state(hwnd) {
                    if let Some(pressed) = state.navigator.pressed.take() {
                        let hit = state.navigator.hit(&state.tab_strip, client, dpi, x, y);

                        if hit == Some(pressed) {
                            match pressed {
                                NavAction::Select(id) => {
                                    state.selection = None;
                                    state.tab_strip.finish_closing();
                                    state.tab_strip.select_id(id);
                                    state.navigator.close();
                                }
                                NavAction::Close(id) => {
                                    state.selection = None;
                                    close_id_or_window(hwnd, state, id);
                                    if state.navigator.is_context() {
                                        state.navigator.close();
                                    } else {
                                        state.navigator.hovered = None;
                                    }
                                }
                                NavAction::Font => {
                                    state.navigator.close();
                                    choose_font = true;
                                }
                            }
                        }
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };

                if handled {
                    let _ = ReleaseCapture();

                    if choose_font && crate::font::choose(hwnd, dpi) {
                        if let Some(state) = get_state(hwnd) {
                            state.terminal_metrics = None;
                            state.selection = None;
                        }
                        crate::ime::set_font(hwnd, dpi);
                    }

                    let _ = InvalidateRect(hwnd, None, false);
                    return LRESULT(0);
                }
                let navigator = get_state(hwnd).and_then(|state| state.navigator_press.take());

                if navigator.is_some() {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                    let open = get_state(hwnd)
                        .is_some_and(|state| state.tab_strip.hit_test(x, y) == TabHit::Overflow);

                    let _ = ReleaseCapture();

                    if open {
                        show_tab_menu(hwnd);
                    }

                    return LRESULT(0);
                }

                let selecting =
                    get_state(hwnd).is_some_and(|state| std::mem::take(&mut state.selecting));

                if selecting {
                    if let Some(state) = get_state(hwnd) {
                        if let Some(cell) = terminal_cell(state, lparam, dpi) {
                            if let Some(selection) = &mut state.selection {
                                selection.end = cell;
                            }
                        }

                        if state.selection.is_some_and(|s| s.anchor == s.end) {
                            state.selection = None;
                        }
                    }

                    let _ = ReleaseCapture();
                    let _ = InvalidateRect(hwnd, None, false);

                    return LRESULT(0);
                }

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
                                    if state.tab_strip.len() == 1 {
                                        let id = state.tab_strip.active_tab().id;
                                        close_id_or_window(hwnd, state, id);
                                    } else {
                                        state.tab_strip.close_tab(idx);
                                    }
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
                    state.scrollbar_drag = None;
                }
                if let Some(state) = get_state(hwnd) {
                    if let Some(capture) = state.terminal_mouse.take() {
                        send_mouse(
                            state,
                            capture.id,
                            crate::mouse::Event::Release(capture.button),
                            capture.cell,
                            0,
                        );
                    }
                }
                if let Some(state) = get_state(hwnd) {
                    state.navigator.pressed = None;
                }
                if let Some(state) = get_state(hwnd) {
                    state.navigator_press = None;
                }

                if let Some(state) = get_state(hwnd) {
                    state.selecting = false;
                }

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

            crate::notification::MESSAGE => {
                crate::notification::callback(hwnd, lparam.0 as u32);
                LRESULT(0)
            }

            WM_TIMER if wparam.0 == 1 => {
                let (changed, animating) = if let Some(state) = get_state(hwnd) {
                    state.sessions.sync(&state.tab_strip, state.terminal_size);

                    (
                        state.sessions.take_dirty(state.tab_strip.active_tab().id),
                        state.pressed_tab_btn == TabHit::None
                            && state.tab_strip.tick_closing(std::time::Instant::now()),
                    )
                } else {
                    (false, false)
                };

                if changed {
                    let _ = InvalidateRect(hwnd, None, false);
                } else if animating {
                    invalidate_titlebar(hwnd);
                }

                let (message, bell) = get_state(hwnd)
                    .map(|state| state.sessions.take_attention())
                    .unwrap_or_default();

                if let Some(message) = message {
                    crate::notification::show(hwnd, &message);
                }
                if bell {
                    crate::notification::flash(hwnd);
                }

                LRESULT(0)
            }

            windows::Win32::UI::WindowsAndMessaging::WM_NCRBUTTONDOWN
                if wparam.0 as u32 == HTCAPTION =>
            {
                LRESULT(0)
            }

            windows::Win32::UI::WindowsAndMessaging::WM_NCRBUTTONUP
                if wparam.0 as u32 == HTCAPTION =>
            {
                let mut point = POINT {
                    x: (lparam.0 & 0xFFFF) as i16 as i32,
                    y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
                };

                let _ = ScreenToClient(hwnd, &mut point);
                if point.y >= 0 && point.y < dpi.px(TITLEBAR_HEIGHT) {
                    show_context(hwnd, point.x, NavAction::Font);
                    LRESULT(0)
                } else {
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                }
            }

            windows::Win32::UI::WindowsAndMessaging::WM_RBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                if y >= 0 && y < dpi.px(TITLEBAR_HEIGHT) {
                    let action =
                        get_state(hwnd).and_then(|state| match state.tab_strip.hit_test(x, y) {
                            TabHit::Tab(idx) | TabHit::CloseTab(idx) => {
                                state.tab_strip.id_at(idx).map(NavAction::Close)
                            }
                            TabHit::Overflow | TabHit::None => Some(NavAction::Font),
                            _ => None,
                        });

                    if let Some(action) = action {
                        show_context(hwnd, x, action);
                        return LRESULT(0);
                    }
                }

                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

                if y >= dpi.px(TITLEBAR_HEIGHT) {
                    if !copy_selection(hwnd) {
                        paste_clipboard(hwnd);
                    }

                    return LRESULT(0);
                }

                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            windows::Win32::UI::WindowsAndMessaging::WM_IME_STARTCOMPOSITION => {
                crate::ime::set_font(hwnd, dpi);
                update_ime_position(hwnd);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            windows::Win32::UI::WindowsAndMessaging::WM_IME_COMPOSITION => {
                update_ime_position(hwnd);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            windows::Win32::UI::WindowsAndMessaging::WM_IME_NOTIFY => {
                if wparam.0 == 5 {
                    // IMN_OPENCANDIDATE
                    update_ime_position(hwnd);
                }

                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_CHAR => {
                if wparam.0 == 9 && key_modifiers().shift {
                    if let Some(state) = get_state(hwnd) {
                        state.selection = None;
                        state
                            .sessions
                            .send(state.tab_strip.active_tab().id, b"\x1b[Z");
                    }

                    let _ = InvalidateRect(hwnd, None, false);
                    return LRESULT(0);
                }
                if wparam.0 == 27 {
                    if let Some(state) = get_state(hwnd) {
                        if state.navigator.open {
                            state.navigator.close();
                            let _ = InvalidateRect(hwnd, None, false);
                            return LRESULT(0);
                        }
                    }
                }
                match wparam.0 {
                    3 => {
                        // Ctrl+C: copy selection or send interrupt.
                        if copy_selection(hwnd) {
                            return LRESULT(0);
                        }
                    }

                    22 => {
                        // Ctrl+V.
                        paste_clipboard(hwnd);
                        return LRESULT(0);
                    }

                    _ => {}
                }

                if let Some(state) = get_state(hwnd) {
                    if state.selection.take().is_some() {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }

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

            WM_KEYDOWN | 0x0104 => {
                let mut modifiers = key_modifiers();

                if msg == 0x0104 && (lparam.0 & (1 << 29)) != 0 {
                    modifiers.alt = true;
                }

                // Open the native font picker without holding WindowState.
                if modifiers.ctrl && modifiers.shift && !modifiers.alt && wparam.0 == 0x46 {
                    if (lparam.0 & (1 << 30)) == 0 && crate::font::choose(hwnd, dpi) {
                        if let Some(state) = get_state(hwnd) {
                            state.terminal_metrics = None;
                            state.selection = None;
                        }
                        crate::ime::set_font(hwnd, dpi);
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                    return LRESULT(0);
                }

                // Preserve the native Alt+F4 window action.
                if modifiers.alt && wparam.0 == 0x73 {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                }

                if let Some(state) = get_state(hwnd) {
                    let id = state.tab_strip.active_tab().id;

                    // Classic local scrollback shortcuts.
                    if modifiers.shift
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && matches!(wparam.0, 0x21 | 0x22)
                        && state.sessions.scroll_info(id).is_some()
                    {
                        let rows = i32::from(state.terminal_size.rows).saturating_sub(1).max(1);

                        let lines = if wparam.0 == 0x21 { rows } else { -rows };

                        state.selection = None;
                        state.sessions.scroll(id, lines);

                        let _ = InvalidateRect(hwnd, None, false);
                        return LRESULT(0);
                    }

                    let application_cursor = state.sessions.application_cursor(id);

                    if let Some(bytes) =
                        crate::keyboard::encode(wparam.0, modifiers, application_cursor)
                    {
                        state.selection = None;
                        state.sessions.send(id, &bytes);

                        let _ = InvalidateRect(hwnd, None, false);
                        return LRESULT(0);
                    }
                }

                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            // WM_SYSCHAR: Alt-modified character input.
            0x0106 => {
                // Keep the Windows system menu shortcut.
                if wparam.0 == 32 || (lparam.0 & (1 << 29)) == 0 {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                }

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
                        let mut bytes = vec![0x1b];
                        bytes.extend_from_slice(text.as_bytes());

                        state.selection = None;
                        state.sessions.send(state.tab_strip.active_tab().id, &bytes);

                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }

                LRESULT(0)
            }
            // WM_MOUSEWHEEL
            0x020A => {
                let mut point = POINT {
                    x: (lparam.0 & 0xFFFF) as i16 as i32,
                    y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
                };

                let _ = ScreenToClient(hwnd, &mut point);
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);

                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;

                if let Some(state) = get_state(hwnd) {
                    if state
                        .navigator
                        .hit(&state.tab_strip, client, dpi, point.x, point.y)
                        .is_some()
                    {
                        state.navigator.scroll(&state.tab_strip, client, dpi, delta);
                        let _ = InvalidateRect(hwnd, None, false);
                        return LRESULT(0);
                    }
                }

                if point.y >= dpi.px(TITLEBAR_HEIGHT)
                    && point.y < client.bottom
                    && point.x >= 0
                    && point.x < client.right
                    && delta != 0
                {
                    if let Some(state) = get_state(hwnd) {
                        let steps = (delta.abs() / 120).max(1) * 3;
                        let lines = steps * delta.signum();
                        let id = state.tab_strip.active_tab().id;

                        if state.sessions.scroll(id, lines) {
                            state.selection = None;
                            let _ = InvalidateRect(hwnd, None, false);
                            return LRESULT(0);
                        }
                    }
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
                crate::notification::remove(hwnd);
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

unsafe fn visible_frame_insets(hwnd: HWND) -> (i32, i32) {
    use windows::Win32::Graphics::{
        Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Gdi::ClientToScreen,
    };

    unsafe {
        let mut frame = RECT::default();
        let mut origin = POINT::default();

        let result = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut frame as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        );

        if result.is_ok() && ClientToScreen(hwnd, &mut origin).as_bool() {
            (
                (origin.x - frame.left).max(0),
                (origin.y - frame.top).max(0),
            )
        } else {
            (0, 0)
        }
    }
}

unsafe fn paint_window(hwnd: HWND) {
    unsafe {
        let dpi = Dpi::for_window(hwnd);
        let mut ps = PAINTSTRUCT::default();
        let screen_hdc = BeginPaint(hwnd, &mut ps);

        let mut client = RECT::default();
        // Preserve the terminal viewport while minimized.
        if IsIconic(hwnd).as_bool()
            || GetClientRect(hwnd, &mut client).is_err()
            || client.right <= 0
            || client.bottom <= 0
        {
            let _ = EndPaint(hwnd, &ps);
            return;
        }

        let width = client.right;
        let height = client.bottom;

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
        let (inset_x, inset_y) = visible_frame_insets(hwnd);
        if let Some(state) = get_state(hwnd) {
            state
                .tab_strip
                .layout(hdc, caption_left, dpi.px(TITLEBAR_HEIGHT), dpi);
            state.tab_strip.align_navigator(inset_x, inset_y);
            state.tab_strip.paint(hdc);

            let metrics = TerminalMetrics::measure(hdc, dpi);
            state.terminal_metrics = Some(metrics);

            // Do not resize ConPTY or VT100 to a transient,
            // unusable viewport during window transitions.
            if body_rect.right - body_rect.left >= metrics.padding * 2 + metrics.cell_width * 2
                && body_rect.bottom - body_rect.top >= metrics.padding * 2 + metrics.cell_height * 2
            {
                state.terminal_size = metrics.size(body_rect);
            }

            state.sessions.sync(&state.tab_strip, state.terminal_size);

            let id = state.tab_strip.active_tab().id;

            if let Some(frame) = state.sessions.frame(id) {
                terminal::paint(
                    hdc,
                    body_rect,
                    dpi,
                    &metrics,
                    &frame,
                    state.selection.filter(|s| s.tab == id.0),
                );
            }
        }

        // 4. 系统三按钮悬停背景与矢量图标
        if let Some(state) = get_state(hwnd) {
            let id = state.tab_strip.active_tab().id;

            if let Some(info) = state.sessions.scroll_info(id) {
                if let Some(geometry) = crate::scrollbar::Geometry::new(client, dpi, info) {
                    geometry.paint(hdc, state.scrollbar_drag.is_some());
                }
            }

            state.navigator.paint(hdc, &state.tab_strip, client, dpi);
        }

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
