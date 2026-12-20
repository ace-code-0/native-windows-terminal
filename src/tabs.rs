mod layout;

use crate::ui::Dpi;
use windows::{
    Win32::{
        Foundation::{COLORREF, POINT, RECT},
        Graphics::Gdi::{
            CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreatePen, CreateSolidBrush,
            DEFAULT_CHARSET, DEFAULT_PITCH, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER,
            DeleteObject, DrawTextW, FF_DONTCARE, FW_NORMAL, FillRect, GetTextExtentPoint32W, HDC,
            HFONT, LineTo, MoveToEx, OUT_DEFAULT_PRECIS, PS_SOLID, SelectObject, SetBkMode,
            SetTextColor, TRANSPARENT,
        },
    },
    core::{HSTRING, w},
};

const TAB_TOP: i32 = 5;
const TAB_LEFT_MARGIN: i32 = 5;
const TAB_GAP: i32 = 1;
const TAB_MIN_PREFERRED: i32 = 96;
const TAB_MAX_WIDTH: i32 = 260;
const TAB_MIN_SHRUNK: i32 = 24;
const CLOSE_BTN_SIZE: i32 = 18;
const CLOSE_BTN_RIGHT_PAD: i32 = 10;
const NEW_TAB_BTN_WIDTH: i32 = 34;
const NEW_TAB_BTN_HEIGHT: i32 = 30;
const DRAG_THRESHOLD_PX: i32 = 6;

pub unsafe fn create_ui_font(height: i32) -> HFONT {
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Segoe UI"),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabId(pub u64);

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: TabId,
    pub title: String,
    preferred_width: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabHit {
    None,
    Tab(usize),
    CloseTab(usize),
    NewTab,
    Overflow,
}

#[derive(Debug, Clone)]
struct TabRects {
    bounds: RECT,
    close_btn: Option<RECT>,
}

#[derive(Debug, Clone, Copy)]
struct DragState {
    tab_id: TabId,
    start_x: i32,
    current_x: i32,
    grab_offset_x: i32,
    active: bool,
}

pub struct TabStrip {
    dpi: Dpi,
    tabs: Vec<Tab>,
    active_idx: usize,
    next_id: u64,
    hovered: TabHit,
    drag: Option<DragState>,
    cached_tabs: Vec<TabRects>,
    cached_new_btn: RECT,
    cached_overflow: RECT,
    cached_hidden: RECT,
    visible: std::ops::Range<usize>,
    strip_right_limit: i32,
    closing: bool,
    closing_since: std::time::Instant,
    close_animation: Option<closing::Animation>,
    layout_size: (i32, i32, u32),
}

impl TabStrip {
    pub fn new() -> Self {
        let mut strip = Self {
            dpi: Dpi::default(),
            tabs: Vec::new(),
            active_idx: 0,
            next_id: 1,
            hovered: TabHit::None,
            drag: None,
            cached_tabs: Vec::new(),
            cached_new_btn: RECT::default(),
            cached_overflow: RECT::default(),
            cached_hidden: RECT::default(),
            visible: 0..0,
            strip_right_limit: 400,
            closing: false,
            closing_since: std::time::Instant::now(),
            close_animation: None,
            layout_size: (0, 0, 0),
        };
        strip.add_tab(crate::config::current().profile.title());
        strip
    }

    pub fn menu_items(&self) -> Vec<(TabId, String, bool)> {
        self.tabs
            .iter()
            .enumerate()
            .map(|(idx, tab)| (tab.id, tab.title.clone(), idx == self.active_idx))
            .collect()
    }

    pub fn overflow_rect(&self) -> RECT {
        self.cached_overflow
    }

    pub fn select_id(&mut self, id: TabId) {
        if let Some(idx) = self.tabs.iter().position(|tab| tab.id == id) {
            self.select_tab(idx);
        }
    }

    pub fn close_id(&mut self, id: TabId) {
        if let Some(idx) = self.tabs.iter().position(|tab| tab.id == id) {
            self.finish_closing();
            self.close_tab(idx);
            self.finish_closing();
        }
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn tab_at(&self, idx: usize) -> Option<&Tab> {
        self.tabs.get(idx)
    }

    pub fn id_at(&self, idx: usize) -> Option<TabId> {
        self.tabs.get(idx).map(|tab| tab.id)
    }

    pub fn align_navigator(&mut self, inset_x: i32, inset_y: i32) {
        let r = &mut self.cached_overflow;
        let width = r.right - r.left;
        let height = r.bottom - r.top;

        let margin = self.dpi.px(TAB_TOP).max(inset_x).max(inset_y);

        r.left = (margin - inset_x).max(0);
        r.top = (margin - inset_y).max(0);
        r.right = r.left + width;
        r.bottom = r.top + height;
    }

    pub fn active_tab(&self) -> &Tab {
        &self.tabs[self.active_idx]
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn add_default_tab(&mut self) {
        self.add_tab(crate::config::current().profile.title());
    }

    pub fn add_tab(&mut self, title: &str) {
        self.finish_closing();
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            title: title.to_owned(),
            preferred_width: self.dpi.px(TAB_MAX_WIDTH),
        });
        self.active_idx = self.tabs.len() - 1;
    }

    pub fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 || idx >= self.tabs.len() {
            return;
        }

        self.drag = None;

        self.close_animation = None;

        let freeze = self.visible.contains(&idx) && self.cached_tabs.len() == self.tabs.len();
        let previous_widths: Vec<i32> = self
            .cached_tabs
            .iter()
            .map(|slot| slot.bounds.right - slot.bounds.left)
            .collect();

        let active = self.active_idx;

        self.tabs.remove(idx);

        self.active_idx = if idx < active {
            active - 1
        } else {
            active.min(self.tabs.len() - 1)
        };

        if self.tabs.len() == 1 {
            self.closing = false;
            self.cached_tabs.clear();
            self.visible = 0..0;
            self.hovered = TabHit::None;
            return;
        }

        if freeze {
            // Keep the rectangles in their original screen slots.
            // The next tab inherits the closed tab's rectangle.
            let closed_slot = self.cached_tabs[idx].clone();

            self.cached_tabs.truncate(self.tabs.len());
            self.visible.end = self.visible.end.min(self.tabs.len());

            if idx > 0 && idx >= self.visible.end {
                // No remaining tab to the right.
                // Keep the original close-button position by
                // extending the preceding tab into the closed slot.
                let previous = idx - 1;

                self.visible.start = self.visible.start.min(previous);

                let slot = &mut self.cached_tabs[previous];

                if slot.bounds.right <= slot.bounds.left {
                    *slot = closed_slot;
                } else {
                    slot.bounds.right = closed_slot.bounds.right;
                    slot.close_btn = closed_slot.close_btn;
                }

                // Preserve the close-button anchor without allowing
                // the preceding tab to exceed the maximum width.
                let max_width = self.dpi.px(TAB_MAX_WIDTH);

                slot.bounds.left = slot.bounds.left.max(slot.bounds.right - max_width);

                self.visible.end = previous + 1;
            }

            for index in self.visible.clone() {
                let slot = &mut self.cached_tabs[index];
                let preferred = self.tabs[index].preferred_width;

                let original_index = if index >= idx { index + 1 } else { index };

                let slot_width = slot.bounds.right - slot.bounds.left;
                let previous_width = previous_widths[original_index];

                let width = if previous_width > 0 {
                    slot_width.min(previous_width)
                } else {
                    slot_width
                };

                let width = width.min(preferred).min(self.dpi.px(TAB_MAX_WIDTH));

                slot.bounds.left = slot.bounds.right - width;
            }

            self.closing = true;
            self.closing_since = std::time::Instant::now();
        } else {
            self.closing = false;
        }

        self.hovered = TabHit::None;
    }

    pub fn finish_closing(&mut self) -> bool {
        let closing = std::mem::take(&mut self.closing);
        let animating = self.close_animation.take().is_some();
        closing || animating
    }

    pub fn select_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.active_idx = idx;
        }
    }

    pub fn begin_drag(&mut self, idx: usize, mouse_x: i32) {
        self.finish_closing();
        if idx >= self.tabs.len() || idx >= self.cached_tabs.len() {
            return;
        }
        let tab_left = self.cached_tabs[idx].bounds.left;
        self.drag = Some(DragState {
            tab_id: self.tabs[idx].id,
            start_x: mouse_x,
            current_x: mouse_x,
            grab_offset_x: (mouse_x - tab_left).max(0),
            active: false,
        });
    }

    pub fn update_drag(&mut self, mouse_x: i32) -> bool {
        let Some(mut drag) = self.drag else {
            return false;
        };

        drag.current_x = mouse_x;

        if !drag.active {
            drag.active = (mouse_x - drag.start_x).abs() >= self.dpi.px(DRAG_THRESHOLD_PX);
        }

        if drag.active {
            if let Some(mut idx) = self.tabs.iter().position(|t| t.id == drag.tab_id) {
                if self.visible.contains(&idx) && self.cached_tabs.len() == self.tabs.len() {
                    let width =
                        self.cached_tabs[idx].bounds.right - self.cached_tabs[idx].bounds.left;

                    let max_left = (self.strip_right_limit - width)
                        .max(self.dpi.px(TAB_LEFT_MARGIN + NEW_TAB_BTN_WIDTH + 4));

                    let center = (mouse_x - drag.grab_offset_x).clamp(
                        self.dpi.px(TAB_LEFT_MARGIN + NEW_TAB_BTN_WIDTH + 4),
                        max_left,
                    ) + width / 2;

                    let direction = if idx > self.visible.start && center < self.tab_center(idx - 1)
                    {
                        -1
                    } else if idx + 1 < self.visible.end && center > self.tab_center(idx + 1) {
                        1
                    } else {
                        0
                    };

                    loop {
                        let next = match direction {
                            -1 if idx > self.visible.start && center < self.tab_center(idx - 1) => {
                                idx - 1
                            }
                            1 if idx + 1 < self.visible.end
                                && center > self.tab_center(idx + 1) =>
                            {
                                idx + 1
                            }
                            _ => break,
                        };

                        self.tabs.swap(idx, next);
                        self.cached_tabs.swap(idx, next);
                        self.active_idx = next;

                        self.reposition_cached_tabs();

                        idx = next;
                    }
                }
            }
        }

        self.drag = Some(drag);
        drag.active
    }

    fn tab_center(&self, idx: usize) -> i32 {
        let bounds = self.cached_tabs[idx].bounds;
        (bounds.left + bounds.right) / 2
    }

    fn reposition_cached_tabs(&mut self) {
        let mut x = self.dpi.px(TAB_LEFT_MARGIN + NEW_TAB_BTN_WIDTH + 4);

        for item in &mut self.cached_tabs[self.visible.clone()] {
            let delta = x - item.bounds.left;

            item.bounds.left += delta;
            item.bounds.right += delta;

            if let Some(close) = &mut item.close_btn {
                close.left += delta;
                close.right += delta;
            }

            x = item.bounds.right + self.dpi.px(TAB_GAP);
        }
    }

    pub fn end_drag(&mut self) -> bool {
        self.drag.take().is_some()
    }

    pub fn set_hovered(&mut self, hit: TabHit) -> bool {
        if self.hovered != hit {
            self.hovered = hit;
            true
        } else {
            false
        }
    }

    pub fn hit_test(&self, x: i32, y: i32) -> TabHit {
        let pt = POINT { x, y };
        if point_in_rect(self.cached_hidden, pt) {
            return TabHit::Overflow;
        }

        if point_in_rect(self.cached_overflow, pt) {
            return TabHit::Overflow;
        }
        if point_in_rect(self.cached_new_btn, pt) {
            return TabHit::NewTab;
        }
        for (idx, item) in self.cached_tabs.iter().enumerate() {
            if let Some(close_r) = item.close_btn {
                if point_in_rect(close_r, pt) {
                    return TabHit::CloseTab(idx);
                }
            }
            if point_in_rect(item.bounds, pt) {
                return TabHit::Tab(idx);
            }
        }
        TabHit::None
    }

    pub unsafe fn layout(
        &mut self,
        hdc: HDC,
        available_right: i32,
        titlebar_height: i32,
        dpi: Dpi,
    ) {
        unsafe {
            let size = (available_right, titlebar_height, dpi.value());

            if self.closing && self.layout_size == size {
                return;
            }

            self.closing = false;

            if self.layout_size != size {
                self.close_animation = None;
            }

            self.layout_size = size;
            self.dpi = dpi;

            let left = dpi.px(TAB_LEFT_MARGIN + NEW_TAB_BTN_WIDTH + 4);
            let gap = dpi.px(TAB_GAP);
            let button = dpi.px(NEW_TAB_BTN_WIDTH);
            let minimum = dpi.px(TAB_MIN_SHRUNK);
            let button_gap = dpi.px(4);
            let right = available_right.max(0);

            self.cached_tabs = vec![
                TabRects {
                    bounds: RECT::default(),
                    close_btn: None,
                };
                self.tabs.len()
            ];
            self.cached_overflow = RECT::default();
            self.cached_hidden = RECT::default();

            let button_rect = |x: i32| {
                let height = dpi.px(NEW_TAB_BTN_HEIGHT);
                let top = (titlebar_height - height) / 2;

                RECT {
                    left: x.min(right),
                    top,
                    right: (x + button).min(right),
                    bottom: top + height,
                }
            };

            self.cached_overflow = button_rect(dpi.px(TAB_LEFT_MARGIN));

            let font = create_ui_font(dpi.px(-17));
            let old_font = SelectObject(hdc, font);

            let preferred: Vec<i32> = self
                .tabs
                .iter_mut()
                .map(|tab| {
                    let wide = HSTRING::from(&tab.title);
                    let mut size = windows::Win32::Foundation::SIZE::default();

                    let _ = GetTextExtentPoint32W(hdc, wide.as_wide(), &mut size);

                    let width = size.cx + dpi.px(14 + CLOSE_BTN_SIZE + CLOSE_BTN_RIGHT_PAD + 10);

                    tab.preferred_width =
                        width.clamp(dpi.px(TAB_MIN_PREFERRED), dpi.px(TAB_MAX_WIDTH));

                    tab.preferred_width
                })
                .collect();

            SelectObject(hdc, old_font);
            let _ = DeleteObject(font);

            let budget = (right - left - button - button_gap).max(0);

            let required = i64::from(minimum) * self.tabs.len() as i64
                + i64::from(gap) * self.tabs.len().saturating_sub(1) as i64;

            let overflow = required > i64::from(budget);

            let hidden_width = dpi.px(52);

            let tab_budget = if overflow {
                (budget - hidden_width - button_gap).max(0)
            } else {
                budget
            };

            self.visible = layout::visible_range(
                self.tabs.len(),
                self.active_idx,
                self.visible.start,
                tab_budget,
                minimum,
                gap,
            );

            let widths =
                layout::fit_widths(&preferred[self.visible.clone()], tab_budget, minimum, gap);

            let mut x = left;
            let top = dpi.px(TAB_TOP);

            for (idx, width) in self.visible.clone().zip(widths) {
                let bounds = RECT {
                    left: x,
                    top,
                    right: x + width,
                    bottom: titlebar_height,
                };

                let close_btn = if width >= minimum {
                    let size = if width < dpi.px(48) {
                        dpi.px(12)
                    } else {
                        dpi.px(CLOSE_BTN_SIZE)
                    };
                    let pad = if width < dpi.px(48) {
                        dpi.px(2)
                    } else {
                        dpi.px(CLOSE_BTN_RIGHT_PAD)
                    };
                    let cy = (top + titlebar_height) / 2;

                    Some(RECT {
                        left: bounds.right - pad - size,
                        top: cy - size / 2,
                        right: bounds.right - pad,
                        bottom: cy - size / 2 + size,
                    })
                } else {
                    None
                };

                self.cached_tabs[idx] = TabRects { bounds, close_btn };

                x += width + gap;
            }

            if !self.visible.is_empty() {
                x -= gap;
            }

            self.strip_right_limit = x;

            if !self.visible.is_empty() {
                x += button_gap;
            }

            if overflow {
                self.cached_hidden = RECT {
                    left: x,
                    top: dpi.px(TAB_TOP),
                    right: (x + hidden_width).min(right),
                    bottom: titlebar_height,
                };
            }

            let preferred_total: i64 = preferred.iter().map(|&width| i64::from(width)).sum::<i64>()
                + i64::from(gap) * self.tabs.len().saturating_sub(1) as i64;

            let pinned = overflow || preferred_total >= i64::from(budget);

            let fixed = (right - button).max(0);

            let new_button_x = if pinned { fixed } else { x.min(fixed) };

            self.cached_new_btn = button_rect(new_button_x);

            let tab_center_y = (dpi.px(TAB_TOP) + titlebar_height) / 2;

            let button_center_y = (self.cached_new_btn.top + self.cached_new_btn.bottom) / 2;

            let dy = tab_center_y - button_center_y;

            self.cached_new_btn.top += dy;
            self.cached_new_btn.bottom += dy;
            self.apply_close_animation(std::time::Instant::now());
        }
    }

    pub unsafe fn paint(&self, hdc: HDC) {
        unsafe {
            let font = create_ui_font(self.dpi.px(-17));
            let old_font = SelectObject(hdc, font);
            let _ = SetBkMode(hdc, TRANSPARENT);

            let dragged_idx = self.drag.and_then(|d| {
                if d.active {
                    self.tabs.iter().position(|t| t.id == d.tab_id)
                } else {
                    None
                }
            });

            // 1. 先绘制非拖拽状态的标签
            for (idx, item) in self.cached_tabs.iter().enumerate() {
                if !self.visible.contains(&idx) || Some(idx) == dragged_idx {
                    continue;
                }
                self.paint_single_tab(hdc, idx, item.bounds, item.close_btn, false);
            }

            // 2. 绘制 '+' 新建标签按钮
            if self.hovered == TabHit::NewTab && dragged_idx.is_none() {
                let hover_bg = CreateSolidBrush(COLORREF(0x003A_342F));
                FillRect(hdc, &self.cached_new_btn, hover_bg);
                let _ = DeleteObject(hover_bg);
            }
            let cx = (self.cached_new_btn.left + self.cached_new_btn.right) / 2;

            let cy = (self.cached_new_btn.top + self.cached_new_btn.bottom) / 2;

            let stroke = self.dpi.px(1).max(1);
            let arm = self.dpi.px(6);

            let x = cx - stroke / 2;
            let y = cy - stroke / 2;

            let horizontal = RECT {
                left: x - arm,
                right: x + stroke + arm,
                top: y,
                bottom: y + stroke,
            };

            let vertical = RECT {
                left: x,
                right: x + stroke,
                top: y - arm,
                bottom: y + stroke + arm,
            };

            let brush = CreateSolidBrush(COLORREF(0x00D8_D8D8));

            FillRect(hdc, &horizontal, brush);
            FillRect(hdc, &vertical, brush);

            let _ = DeleteObject(brush);

            if self.cached_hidden.right > self.cached_hidden.left {
                let hidden = self.tabs.len().saturating_sub(self.visible.len());

                if hidden > 0 {
                    let mut area = self.cached_hidden;

                    let active_hidden = !self.visible.contains(&self.active_idx);

                    let color = if active_hidden {
                        COLORREF(0x0017_1412)
                    } else {
                        COLORREF(0x002B_2622)
                    };

                    let brush = CreateSolidBrush(color);
                    FillRect(hdc, &area, brush);
                    let _ = DeleteObject(brush);

                    SetTextColor(hdc, COLORREF(0x00E6_E6E6));

                    let label = format!("…{hidden}");
                    let mut wide: Vec<u16> = label.encode_utf16().collect();

                    let _ = DrawTextW(
                        hdc,
                        &mut wide,
                        &mut area,
                        windows::Win32::Graphics::Gdi::DT_CENTER
                            | DT_VCENTER
                            | DT_SINGLELINE
                            | DT_END_ELLIPSIS,
                    );
                }
            }

            if self.cached_overflow.right > self.cached_overflow.left {
                let r = self.cached_overflow;

                if self.hovered == TabHit::Overflow {
                    let brush = CreateSolidBrush(COLORREF(0x003A_342F));
                    FillRect(hdc, &r, brush);
                    let _ = DeleteObject(brush);
                }

                let cx = (r.left + r.right) / 2;
                let cy = (r.top + r.bottom) / 2;
                let dx = self.dpi.px(5);
                let dy = self.dpi.px(3);

                let pen = CreatePen(PS_SOLID, self.dpi.px(1), COLORREF(0x00D8_D8D8));
                let old = SelectObject(hdc, pen);

                let _ = MoveToEx(hdc, cx - dx, cy - dy, None);
                let _ = LineTo(hdc, cx, cy + dy);
                let _ = LineTo(hdc, cx + dx, cy - dy);

                SelectObject(hdc, old);
                let _ = DeleteObject(pen);
            }

            // 3. 最后绘制正在拖拽的标签（浮动置于最顶层）
            if let (Some(idx), Some(drag)) = (dragged_idx, self.drag) {
                let slot = &self.cached_tabs[idx];
                let w = slot.bounds.right - slot.bounds.left;
                let max_left = (self.strip_right_limit - w)
                    .max(self.dpi.px(TAB_LEFT_MARGIN + NEW_TAB_BTN_WIDTH + 4));
                let visual_left = (drag.current_x - drag.grab_offset_x).clamp(
                    self.dpi.px(TAB_LEFT_MARGIN + NEW_TAB_BTN_WIDTH + 4),
                    max_left,
                );
                let delta_x = visual_left - slot.bounds.left;

                let floating_bounds = RECT {
                    left: visual_left,
                    top: slot.bounds.top,
                    right: visual_left + w,
                    bottom: slot.bounds.bottom,
                };
                let floating_close = slot.close_btn.map(|r| RECT {
                    left: r.left + delta_x,
                    top: r.top,
                    right: r.right + delta_x,
                    bottom: r.bottom,
                });

                self.paint_single_tab(hdc, idx, floating_bounds, floating_close, true);
            }

            SelectObject(hdc, old_font);
            let _ = DeleteObject(font);
        }
    }

    unsafe fn paint_single_tab(
        &self,
        hdc: HDC,
        idx: usize,
        bounds: RECT,
        close_btn: Option<RECT>,
        is_floating: bool,
    ) {
        unsafe {
            let is_active = idx == self.active_idx;
            let is_hovered = !is_floating
                && matches!(
                    self.hovered,
                    TabHit::Tab(h) | TabHit::CloseTab(h) if h == idx
                );

            let bg_color = if is_floating {
                COLORREF(0x0024_1F1C)
            } else if is_active {
                COLORREF(0x0017_1412)
            } else if is_hovered {
                COLORREF(0x0033_2D28)
            } else {
                COLORREF(0x002B_2622)
            };

            let brush = CreateSolidBrush(bg_color);
            FillRect(hdc, &bounds, brush);
            let _ = DeleteObject(brush);

            if is_active {
                let accent = CreateSolidBrush(COLORREF(0x00FF_C24C));
                let bar = RECT {
                    left: bounds.left,
                    top: bounds.top,
                    right: bounds.right,
                    bottom: bounds.top + self.dpi.px(2),
                };
                FillRect(hdc, &bar, accent);
                let _ = DeleteObject(accent);
            }

            let width = bounds.right - bounds.left;
            let compact = width <= self.dpi.px(42);

            let padding = if compact {
                self.dpi.px(2)
            } else {
                self.dpi.px(12)
            };

            let close_btn = if compact && !is_hovered && !self.closing {
                None
            } else {
                close_btn
            };

            let text_right = close_btn
                .map(|r| r.left - self.dpi.px(4))
                .unwrap_or(bounds.right - padding);

            let mut text_rect = RECT {
                left: bounds.left + padding,
                top: bounds.top,
                right: text_right.max(bounds.left + padding),
                bottom: bounds.bottom,
            };

            let text_color = if is_active {
                COLORREF(0x00F3_F3F3)
            } else {
                COLORREF(0x00AA_AAAA)
            };
            SetTextColor(hdc, text_color);

            let title = if compact && close_btn.is_some() {
                String::new()
            } else if compact {
                self.tabs[idx].title.chars().take(2).collect::<String>()
            } else {
                self.tabs[idx].title.clone()
            };

            let mut wide: Vec<u16> = title.encode_utf16().collect();
            let _ = DrawTextW(
                hdc,
                &mut wide,
                &mut text_rect,
                (if compact {
                    windows::Win32::Graphics::Gdi::DT_CENTER
                } else {
                    DT_LEFT
                }) | DT_VCENTER
                    | DT_SINGLELINE
                    | DT_END_ELLIPSIS,
            );

            if let Some(close_r) = close_btn {
                if !is_floating && self.hovered == TabHit::CloseTab(idx) {
                    let hover_bg = CreateSolidBrush(COLORREF(0x0045_3E38));
                    FillRect(hdc, &close_r, hover_bg);
                    let _ = DeleteObject(hover_bg);
                }
                let pen = CreatePen(PS_SOLID, self.dpi.px(1), COLORREF(0x00CC_CCCC));
                let old_pen = SelectObject(hdc, pen);
                let cx = (close_r.left + close_r.right) / 2;
                let cy = (close_r.top + close_r.bottom) / 2;
                let r = self.dpi.px(4).max(1);
                let _ = MoveToEx(hdc, cx - r, cy - r, None);
                let _ = LineTo(hdc, cx + r + 1, cy + r + 1);
                let _ = MoveToEx(hdc, cx + r, cy - r, None);
                let _ = LineTo(hdc, cx - r - 1, cy + r + 1);
                SelectObject(hdc, old_pen);
                let _ = DeleteObject(pen);
            }
        }
    }
}

fn point_in_rect(r: RECT, pt: POINT) -> bool {
    pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
}

mod closing;
