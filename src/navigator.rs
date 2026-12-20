use crate::{
    tabs::{TabId, TabStrip, create_ui_font},
    ui::Dpi,
    window::TITLEBAR_HEIGHT,
};

use windows::Win32::{
    Foundation::{COLORREF, RECT},
    Graphics::Gdi::*,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Select(TabId),
    Close(TabId),
    Font,
}

#[derive(Default)]
pub struct Navigator {
    pub open: bool,
    pub pressed: Option<Action>,
    pub hovered: Option<Action>,
    context: Option<Context>,
    first: usize,
}

#[derive(Clone, Copy)]
struct Context {
    x: i32,
    action: Action,
}

struct Layout {
    bounds: RECT,
    first: usize,
    rows: usize,
    row_height: i32,
    close_width: i32,
}

impl Layout {
    fn row(&self, index: usize) -> RECT {
        let top = self.bounds.top + index as i32 * self.row_height;
        RECT {
            left: self.bounds.left,
            top,
            right: self.bounds.right,
            bottom: top + self.row_height,
        }
    }
}

impl Navigator {
    pub fn toggle(&mut self, tabs: &TabStrip) {
        if self.open && self.context.is_none() {
            self.close();
        } else {
            self.close();
            self.open = true;
            self.first = (0..tabs.len())
                .find(|&i| tabs.id_at(i) == Some(tabs.active_tab().id))
                .unwrap_or(0);
        }
    }

    pub fn open_context(&mut self, x: i32, action: Action) {
        self.close();
        self.context = Some(Context { x, action });
        self.open = true;
    }

    pub fn is_context(&self) -> bool {
        self.context.is_some()
    }

    pub fn close(&mut self) {
        self.context = None;
        self.open = false;
        self.pressed = None;
        self.hovered = None;
    }

    fn layout(&self, tabs: &TabStrip, client: RECT, dpi: Dpi) -> Option<Layout> {
        if !self.open {
            return None;
        }

        if let Some(context) = self.context {
            let width = dpi.px(260).min(client.right.max(0));
            let top = dpi.px(TITLEBAR_HEIGHT);
            let row_height = dpi.px(32).max(1);
            let left = context.x.clamp(0, (client.right - width).max(0));

            if width < dpi.px(80) || client.bottom - top < row_height {
                return None;
            }

            return Some(Layout {
                bounds: RECT {
                    left,
                    top,
                    right: left + width,
                    bottom: top + row_height,
                },
                first: 0,
                rows: 1,
                row_height,
                close_width: 0,
            });
        }

        let left = tabs.overflow_rect().left.max(0);
        let top = dpi.px(TITLEBAR_HEIGHT);
        let row_height = dpi.px(32).max(1);
        let width = dpi.px(280).min(client.right - left);
        let available = (client.bottom - top).max(0);

        let rows = (available / row_height).max(0) as usize;
        let rows = rows.min(12).min(tabs.len());

        if rows == 0 || width < dpi.px(80) {
            return None;
        }

        Some(Layout {
            bounds: RECT {
                left,
                top,
                right: left + width,
                bottom: top + rows as i32 * row_height,
            },
            first: self.first.min(tabs.len().saturating_sub(rows)),
            rows,
            row_height,
            close_width: dpi.px(34),
        })
    }

    pub fn hit(&self, tabs: &TabStrip, client: RECT, dpi: Dpi, x: i32, y: i32) -> Option<Action> {
        let layout = self.layout(tabs, client, dpi)?;
        let r = layout.bounds;

        if x < r.left || x >= r.right || y < r.top || y >= r.bottom {
            return None;
        }

        if let Some(context) = self.context {
            return Some(context.action);
        }

        let index = layout.first + ((y - r.top) / layout.row_height) as usize;

        let id = tabs.id_at(index)?;

        if x >= r.right - layout.close_width {
            Some(Action::Close(id))
        } else {
            Some(Action::Select(id))
        }
    }

    pub fn scroll(&mut self, tabs: &TabStrip, client: RECT, dpi: Dpi, delta: i32) {
        if self.context.is_some() {
            return;
        }
        if let Some(layout) = self.layout(tabs, client, dpi) {
            let steps = (delta.abs() / 120).max(1) as usize * 3;

            self.first = if delta > 0 {
                layout.first.saturating_sub(steps)
            } else if delta < 0 {
                layout.first.saturating_add(steps)
            } else {
                layout.first
            }
            .min(tabs.len().saturating_sub(layout.rows));

            self.hovered = None;
        }
    }

    pub unsafe fn paint(&self, hdc: HDC, tabs: &TabStrip, client: RECT, dpi: Dpi) {
        let Some(layout) = self.layout(tabs, client, dpi) else {
            return;
        };

        unsafe {
            let font = create_ui_font(dpi.px(-16));
            let old_font = SelectObject(hdc, font);
            let old_mode = SetBkMode(hdc, TRANSPARENT);

            fill(hdc, layout.bounds, 0x002C2926);

            if let Some(context) = self.context {
                let row = layout.row(0);
                if self.hovered == Some(context.action) {
                    fill(hdc, row, 0x00413C36);
                }

                SetTextColor(hdc, COLORREF(0x00E6E6E6));
                let label = match context.action {
                    Action::Font => "Terminal Font...",
                    Action::Close(_) => "Close tab",
                    Action::Select(_) => "Select tab",
                };

                let mut text_rect = RECT {
                    left: row.left + dpi.px(12),
                    right: row.right - dpi.px(8),
                    ..row
                };

                let mut wide: Vec<u16> = label.encode_utf16().collect();
                DrawTextW(
                    hdc,
                    &mut wide,
                    &mut text_rect,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );

                let _ = SetBkMode(hdc, BACKGROUND_MODE(old_mode as _));
                SelectObject(hdc, old_font);
                let _ = DeleteObject(font);
                return;
            }

            for i in 0..layout.rows {
                let Some(tab) = tabs.tab_at(layout.first + i) else {
                    continue;
                };

                let row = layout.row(i);
                let active = tab.id == tabs.active_tab().id;
                let selected = Action::Select(tab.id);
                let closing = Action::Close(tab.id);

                if self.hovered == Some(selected) {
                    fill(hdc, row, 0x00413C36);
                } else if active {
                    fill(hdc, row, 0x0044382C);
                }

                let close = RECT {
                    left: row.right - layout.close_width,
                    ..row
                };

                if self.hovered == Some(closing) {
                    fill(hdc, close, 0x00604B40);
                }

                SetTextColor(hdc, COLORREF(0x00E6E6E6));

                let label = format!("#{}   {}", tab.id.0, tab.title);
                let mut text_rect = RECT {
                    left: row.left + dpi.px(12),
                    right: close.left - dpi.px(4),
                    ..row
                };

                let mut wide: Vec<u16> = label.encode_utf16().collect();

                DrawTextW(
                    hdc,
                    &mut wide,
                    &mut text_rect,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );

                SetTextColor(
                    hdc,
                    COLORREF(if tabs.len() > 1 {
                        0x00DDDDDD
                    } else {
                        0x00666666
                    }),
                );

                let cx = (close.left + close.right) / 2;
                let cy = (close.top + close.bottom) / 2;
                let half = dpi.px(8);

                let color = if self.hovered == Some(closing) {
                    COLORREF(0x00FFFFFF)
                } else {
                    COLORREF(0x00DDDDDD)
                };

                let pen = CreatePen(PS_SOLID, dpi.px(1).max(1), color);

                let old_pen = SelectObject(hdc, pen);

                let _ = MoveToEx(hdc, cx - half, cy - half, None);
                let _ = LineTo(hdc, cx + half, cy + half);

                let _ = MoveToEx(hdc, cx + half, cy - half, None);
                let _ = LineTo(hdc, cx - half, cy + half);

                SelectObject(hdc, old_pen);
                let _ = DeleteObject(pen);
            }

            let _ = SetBkMode(hdc, BACKGROUND_MODE(old_mode as _));
            SelectObject(hdc, old_font);
            let _ = DeleteObject(font);
        }
    }
}

unsafe fn fill(hdc: HDC, rect: RECT, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(color));
        FillRect(hdc, &rect, brush);
        let _ = DeleteObject(brush);
    }
}
