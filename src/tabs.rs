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
const TAB_LEFT_MARGIN: i32 = 8;
const TAB_GAP: i32 = 2;
const TAB_MIN_PREFERRED: i32 = 96;
const TAB_MAX_WIDTH: i32 = 260;
const TAB_MIN_SHRUNK: i32 = 56;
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabHit {
    None,
    Tab(usize),
    CloseTab(usize),
    NewTab,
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
    next_seq: u32,
    hovered: TabHit,
    drag: Option<DragState>,
    cached_tabs: Vec<TabRects>,
    cached_new_btn: RECT,
    strip_right_limit: i32,
}

impl TabStrip {
    pub fn new() -> Self {
        let mut strip = Self {
            dpi: Dpi::default(),
            tabs: Vec::new(),
            active_idx: 0,
            next_id: 1,
            next_seq: 1,
            hovered: TabHit::None,
            drag: None,
            cached_tabs: Vec::new(),
            cached_new_btn: RECT::default(),
            strip_right_limit: 400,
        };
        strip.add_tab("PowerShell 7");
        strip
    }

    pub fn active_tab(&self) -> &Tab {
        &self.tabs[self.active_idx]
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn add_default_tab(&mut self) {
        let titles = [
            "PowerShell 7",
            "cmd.exe",
            "Ubuntu (WSL)",
            "C:\\code\\rust\\native-windows-terminal",
        ];
        let title = titles[(self.next_seq as usize - 1) % titles.len()];
        self.add_tab(title);
    }

    pub fn add_tab(&mut self, title: &str) {
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.next_seq += 1;
        self.tabs.push(Tab {
            id,
            title: title.to_owned(),
        });
        self.active_idx = self.tabs.len() - 1;
    }

    pub fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 || idx >= self.tabs.len() {
            return;
        }
        self.drag = None;
        self.tabs.remove(idx);
        if self.active_idx >= self.tabs.len() {
            self.active_idx = self.tabs.len() - 1;
        } else if idx < self.active_idx {
            self.active_idx -= 1;
        }
        self.hovered = TabHit::None;
    }

    pub fn select_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.active_idx = idx;
        }
    }

    pub fn begin_drag(&mut self, idx: usize, mouse_x: i32) {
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
                if self.cached_tabs.len() == self.tabs.len() {
                    let width =
                        self.cached_tabs[idx].bounds.right - self.cached_tabs[idx].bounds.left;

                    let max_left =
                        (self.strip_right_limit - width).max(self.dpi.px(TAB_LEFT_MARGIN));

                    let center = (mouse_x - drag.grab_offset_x)
                        .clamp(self.dpi.px(TAB_LEFT_MARGIN), max_left)
                        + width / 2;

                    let direction = if idx > 0 && center < self.tab_center(idx - 1) {
                        -1
                    } else if idx + 1 < self.tabs.len() && center > self.tab_center(idx + 1) {
                        1
                    } else {
                        0
                    };

                    loop {
                        let next = match direction {
                            -1 if idx > 0 && center < self.tab_center(idx - 1) => idx - 1,
                            1 if idx + 1 < self.tabs.len() && center > self.tab_center(idx + 1) => {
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
        let mut x = self.dpi.px(TAB_LEFT_MARGIN);

        for item in &mut self.cached_tabs {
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
            self.dpi = dpi;
            self.cached_tabs.clear();
            self.strip_right_limit =
                (available_right - self.dpi.px(NEW_TAB_BTN_WIDTH) - self.dpi.px(10))
                    .max(self.dpi.px(60));

            if self.tabs.len() <= 1 {
                let top = (titlebar_height - self.dpi.px(NEW_TAB_BTN_HEIGHT)) / 2;
                self.cached_new_btn = RECT {
                    left: self.dpi.px(TAB_LEFT_MARGIN),
                    top,
                    right: self.dpi.px(TAB_LEFT_MARGIN) + self.dpi.px(NEW_TAB_BTN_WIDTH),
                    bottom: top + self.dpi.px(NEW_TAB_BTN_HEIGHT),
                };
                return;
            }

            let font = create_ui_font(self.dpi.px(-17));
            let old_font = SelectObject(hdc, font);

            let mut preferred_widths = Vec::with_capacity(self.tabs.len());
            for tab in &self.tabs {
                let wide = HSTRING::from(&tab.title);
                let mut sz = windows::Win32::Foundation::SIZE::default();
                let _ = GetTextExtentPoint32W(hdc, wide.as_wide(), &mut sz);
                let content_w = sz.cx
                    + self.dpi.px(14)
                    + self.dpi.px(CLOSE_BTN_SIZE)
                    + self.dpi.px(CLOSE_BTN_RIGHT_PAD)
                    + self.dpi.px(10);
                preferred_widths.push(
                    content_w.clamp(self.dpi.px(TAB_MIN_PREFERRED), self.dpi.px(TAB_MAX_WIDTH)),
                );
            }

            SelectObject(hdc, old_font);
            let _ = DeleteObject(font);

            let max_strip_w =
                (self.strip_right_limit - self.dpi.px(TAB_LEFT_MARGIN)).max(self.dpi.px(60));
            let total_gaps = self.dpi.px(TAB_GAP) * (self.tabs.len().saturating_sub(1) as i32);
            let sum_preferred: i32 = preferred_widths.iter().sum();

            let scale = if sum_preferred + total_gaps > max_strip_w && sum_preferred > 0 {
                ((max_strip_w - total_gaps).max(self.dpi.px(40)) as f32) / (sum_preferred as f32)
            } else {
                1.0
            };

            let mut cursor_x = self.dpi.px(TAB_LEFT_MARGIN);
            for pref_w in preferred_widths {
                let w = ((pref_w as f32 * scale).round() as i32).max(self.dpi.px(TAB_MIN_SHRUNK));
                let bounds = RECT {
                    left: cursor_x,
                    top: self.dpi.px(TAB_TOP),
                    right: cursor_x + w,
                    bottom: titlebar_height,
                };
                let close_btn = if w >= self.dpi.px(76) {
                    let cy = (self.dpi.px(TAB_TOP) + titlebar_height) / 2;
                    Some(RECT {
                        left: bounds.right
                            - self.dpi.px(CLOSE_BTN_RIGHT_PAD)
                            - self.dpi.px(CLOSE_BTN_SIZE),
                        top: cy - self.dpi.px(CLOSE_BTN_SIZE) / 2,
                        right: bounds.right - self.dpi.px(CLOSE_BTN_RIGHT_PAD),
                        bottom: cy + self.dpi.px(CLOSE_BTN_SIZE) / 2,
                    })
                } else {
                    None
                };
                self.cached_tabs.push(TabRects { bounds, close_btn });
                cursor_x += w + self.dpi.px(TAB_GAP);
            }

            let btn_top = (titlebar_height - self.dpi.px(NEW_TAB_BTN_HEIGHT)) / 2;
            let btn_left = cursor_x + self.dpi.px(4);
            self.cached_new_btn = RECT {
                left: btn_left,
                top: btn_top,
                right: btn_left + self.dpi.px(NEW_TAB_BTN_WIDTH),
                bottom: btn_top + self.dpi.px(NEW_TAB_BTN_HEIGHT),
            };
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
                if Some(idx) == dragged_idx {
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
            let pen = CreatePen(PS_SOLID, self.dpi.px(1), COLORREF(0x00D8_D8D8));
            let old_pen = SelectObject(hdc, pen);
            let cx = (self.cached_new_btn.left + self.cached_new_btn.right) / 2;
            let cy = (self.cached_new_btn.top + self.cached_new_btn.bottom) / 2;
            let _ = MoveToEx(hdc, cx - self.dpi.px(6), cy, None);
            let _ = LineTo(hdc, cx + self.dpi.px(7), cy);
            let _ = MoveToEx(hdc, cx, cy - self.dpi.px(6), None);
            let _ = LineTo(hdc, cx, cy + self.dpi.px(7));
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(pen);

            // 3. 最后绘制正在拖拽的标签（浮动置于最顶层）
            if let (Some(idx), Some(drag)) = (dragged_idx, self.drag) {
                let slot = &self.cached_tabs[idx];
                let w = slot.bounds.right - slot.bounds.left;
                let max_left = (self.strip_right_limit - w).max(self.dpi.px(TAB_LEFT_MARGIN));
                let visual_left = (drag.current_x - drag.grab_offset_x)
                    .clamp(self.dpi.px(TAB_LEFT_MARGIN), max_left);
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

            let text_right = close_btn
                .map(|r| r.left - self.dpi.px(6))
                .unwrap_or(bounds.right - self.dpi.px(8));
            let mut text_rect = RECT {
                left: bounds.left + self.dpi.px(12),
                top: bounds.top,
                right: text_right.max(bounds.left + self.dpi.px(16)),
                bottom: bounds.bottom,
            };
            let text_color = if is_active {
                COLORREF(0x00F3_F3F3)
            } else {
                COLORREF(0x00AA_AAAA)
            };
            SetTextColor(hdc, text_color);

            let mut wide: Vec<u16> = self.tabs[idx].title.encode_utf16().collect();
            let _ = DrawTextW(
                hdc,
                &mut wide,
                &mut text_rect,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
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
                let _ = MoveToEx(hdc, cx - self.dpi.px(4), cy - self.dpi.px(4), None);
                let _ = LineTo(hdc, cx + self.dpi.px(5), cy + self.dpi.px(5));
                let _ = MoveToEx(hdc, cx + self.dpi.px(4), cy - self.dpi.px(4), None);
                let _ = LineTo(hdc, cx - self.dpi.px(5), cy + self.dpi.px(5));
                SelectObject(hdc, old_pen);
                let _ = DeleteObject(pen);
            }
        }
    }
}

fn point_in_rect(r: RECT, pt: POINT) -> bool {
    pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
}
