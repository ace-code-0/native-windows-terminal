use windows::Win32::{
    Foundation::{COLORREF, RECT},
    Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, HDC},
};

use crate::ui::Dpi;

#[derive(Clone, Copy)]
pub struct Info {
    pub history: usize,
    pub offset: usize,
    pub rows: usize,
}

#[derive(Clone, Copy)]
pub struct Geometry {
    pub track: RECT,
    pub thumb: RECT,
    history: usize,
}

impl Geometry {
    pub fn new(client: RECT, dpi: Dpi, info: Info) -> Option<Self> {
        if info.history == 0 {
            return None;
        }

        let track = RECT {
            left: client.right - dpi.px(8),
            right: client.right - dpi.px(2),
            top: dpi.px(crate::window::TITLEBAR_HEIGHT + 8),
            bottom: client.bottom - dpi.px(8),
        };

        let height = track.bottom - track.top;

        if height <= 0 {
            return None;
        }

        let total = info.history + info.rows;

        let thumb_height = ((height as i64 * info.rows as i64) / total.max(1) as i64) as i32;

        let thumb_height = thumb_height.max(dpi.px(24)).min(height);

        let travel = height - thumb_height;

        let from_top = info.history - info.offset.min(info.history);

        let y = track.top + ((travel as i64 * from_top as i64) / info.history as i64) as i32;

        Some(Self {
            track,
            thumb: RECT {
                left: track.left,
                right: track.right,
                top: y,
                bottom: y + thumb_height,
            },
            history: info.history,
        })
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.track.left && x < self.track.right && y >= self.track.top && y < self.track.bottom
    }

    pub fn grab(&self, y: i32) -> i32 {
        if y >= self.thumb.top && y < self.thumb.bottom {
            y - self.thumb.top
        } else {
            (self.thumb.bottom - self.thumb.top) / 2
        }
    }

    pub fn offset_at(&self, y: i32, grab: i32) -> usize {
        let height = self.thumb.bottom - self.thumb.top;
        let travel = (self.track.bottom - self.track.top - height).max(1);

        let position = (y - grab - self.track.top).clamp(0, travel);

        self.history - ((position as i64 * self.history as i64) / travel as i64) as usize
    }

    pub unsafe fn paint(&self, hdc: HDC, dragging: bool) {
        unsafe {
            let track = CreateSolidBrush(COLORREF(0x002B2926));

            let thumb = CreateSolidBrush(COLORREF(if dragging { 0x00999999 } else { 0x00666666 }));

            FillRect(hdc, &self.track, track);
            FillRect(hdc, &self.thumb, thumb);

            let _ = DeleteObject(track);
            let _ = DeleteObject(thumb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrollbar_limits() {
        let geometry = Geometry::new(
            RECT {
                right: 800,
                bottom: 600,
                ..Default::default()
            },
            Dpi::default(),
            Info {
                history: 1000,
                offset: 0,
                rows: 24,
            },
        )
        .unwrap();

        assert_eq!(geometry.offset_at(geometry.track.top, 0), 1000);

        assert_eq!(geometry.offset_at(geometry.track.bottom, 0), 0);
    }
}
