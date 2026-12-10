use portable_pty::PtySize;

use crate::{session::Frame, ui::Dpi};

use windows::{
    Win32::{
        Foundation::{COLORREF, RECT, SIZE},
        Graphics::Gdi::*,
    },
    core::w,
};

pub struct TerminalMetrics {
    pub cell_width: i32,
    pub cell_height: i32,
    pub padding: i32,
}

unsafe fn font(dpi: Dpi) -> HFONT {
    unsafe {
        CreateFontW(
            dpi.px(-18),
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
            FIXED_PITCH.0 as u32,
            w!("Consolas"),
        )
    }
}

impl TerminalMetrics {
    pub unsafe fn measure(hdc: HDC, dpi: Dpi) -> Self {
        unsafe {
            let font = font(dpi);
            let old = SelectObject(hdc, font);

            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &[b'M' as u16], &mut size);

            SelectObject(hdc, old);
            let _ = DeleteObject(font);

            Self {
                cell_width: size.cx.max(1),
                cell_height: size.cy.max(dpi.px(22)),
                padding: dpi.px(8),
            }
        }
    }

    pub fn size(&self, rect: RECT) -> PtySize {
        let width = (rect.right - rect.left - self.padding * 2).max(1);
        let height = (rect.bottom - rect.top - self.padding * 2).max(1);

        PtySize {
            cols: (width / self.cell_width).clamp(1, 1000) as u16,
            rows: (height / self.cell_height).clamp(1, 500) as u16,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

pub unsafe fn paint(hdc: HDC, rect: RECT, dpi: Dpi, metrics: &TerminalMetrics, frame: &Frame) {
    unsafe {
        let font = font(dpi);
        let old_font = SelectObject(hdc, font);

        let _ = SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x00E6_E6E6));

        let left = rect.left + metrics.padding;
        let top = rect.top + metrics.padding;

        let saved = SaveDC(hdc);

        IntersectClipRect(hdc, rect.left, rect.top, rect.right, rect.bottom);

        for (row, line) in frame.lines.iter().enumerate() {
            let y = top + row as i32 * metrics.cell_height;

            if y >= rect.bottom {
                break;
            }

            let wide: Vec<u16> = line.encode_utf16().collect();
            let _ = TextOutW(hdc, left, y, &wide);
        }

        if let Some((row, col)) = frame.cursor {
            let x = left + i32::from(col) * metrics.cell_width;
            let y = top + i32::from(row) * metrics.cell_height;

            let cursor = RECT {
                left: x,
                top: y,
                right: x + dpi.px(2),
                bottom: y + metrics.cell_height,
            };

            let brush = CreateSolidBrush(COLORREF(0x00DD_DDDD));
            FillRect(hdc, &cursor, brush);
            let _ = DeleteObject(brush);
        }

        if !frame.status.is_empty() {
            SetTextColor(hdc, COLORREF(0x0080_C0FF));

            let wide: Vec<u16> = frame.status.encode_utf16().collect();

            let y = if frame.lines.iter().all(String::is_empty) {
                top
            } else {
                rect.bottom - metrics.cell_height
            };

            let _ = TextOutW(hdc, left, y, &wide);
        }

        if saved != 0 {
            let _ = RestoreDC(hdc, saved);
        }

        SelectObject(hdc, old_font);
        let _ = DeleteObject(font);
    }
}
