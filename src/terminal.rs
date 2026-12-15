use crate::selection::Selection;
use portable_pty::PtySize;

use crate::{session::Frame, ui::Dpi};

use windows::{
    Win32::{
        Foundation::{COLORREF, RECT, SIZE},
        Graphics::Gdi::*,
    },
    core::w,
};

const PALETTE: [u32; 16] = [
    0x0C0C0C, 0xC50F1F, 0x13A10E, 0xC19C00, 0x0037DA, 0x881798, 0x3A96DD, 0xCCCCCC, 0x767676,
    0xE74856, 0x16C60C, 0xF9F1A5, 0x3B78FF, 0xB4009E, 0x61D6D6, 0xF2F2F2,
];

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

fn hex_color(value: u32) -> COLORREF {
    rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

fn ansi_color(color: vt100::Color, foreground: bool) -> COLORREF {
    match color {
        vt100::Color::Default => {
            if foreground {
                hex_color(0xE6E6E6)
            } else {
                hex_color(0x121417)
            }
        }

        vt100::Color::Rgb(r, g, b) => rgb(r, g, b),

        vt100::Color::Idx(i) => match i {
            0..=15 => hex_color(PALETTE[i as usize]),

            16..=231 => {
                let n = i - 16;
                let levels = [0, 95, 135, 175, 215, 255];

                rgb(
                    levels[(n / 36) as usize],
                    levels[((n / 6) % 6) as usize],
                    levels[(n % 6) as usize],
                )
            }

            232..=255 => {
                let gray = 8 + (i - 232) * 10;
                rgb(gray, gray, gray)
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_palette() {
        assert_eq!(ansi_color(vt100::Color::Idx(16), true), rgb(0, 0, 0));
        assert_eq!(ansi_color(vt100::Color::Idx(196), true), rgb(255, 0, 0));
        assert_eq!(ansi_color(vt100::Color::Idx(231), true), rgb(255, 255, 255));
        assert_eq!(ansi_color(vt100::Color::Idx(255), true), rgb(238, 238, 238));
        assert_eq!(
            ansi_color(vt100::Color::Rgb(12, 34, 56), true),
            rgb(12, 34, 56)
        );
    }
}

#[derive(Clone, Copy)]
pub struct TerminalMetrics {
    pub cell_width: i32,
    pub cell_height: i32,
    pub padding: i32,
}

unsafe fn font(dpi: Dpi) -> HFONT {
    unsafe { styled_font(dpi, 0) }
}

unsafe fn styled_font(dpi: Dpi, style: usize) -> HFONT {
    unsafe {
        CreateFontW(
            dpi.px(-18),
            0,
            0,
            0,
            if style & 1 != 0 {
                FW_BOLD.0 as i32
            } else {
                FW_NORMAL.0 as i32
            },
            (style & 2 != 0) as u32,
            (style & 4 != 0) as u32,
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

pub unsafe fn paint(
    hdc: HDC,
    rect: RECT,
    dpi: Dpi,
    metrics: &TerminalMetrics,
    frame: &Frame,
    selection: Option<Selection>,
) {
    unsafe {
        let font = font(dpi);
        let old_font = SelectObject(hdc, font);

        let _ = SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x00E6_E6E6));

        let left = rect.left + metrics.padding;
        let top = rect.top + metrics.padding;

        let saved = SaveDC(hdc);

        IntersectClipRect(hdc, rect.left, rect.top, rect.right, rect.bottom);

        let selection = selection.map(|s| s.normalized(frame));

        let fonts: Vec<HFONT> = (0..8).map(|style| styled_font(dpi, style)).collect();

        // Pass 1: cell backgrounds.
        for (row, cells) in frame.cells.iter().enumerate() {
            let y = top + row as i32 * metrics.cell_height;

            if y >= rect.bottom {
                break;
            }

            let mut col = 0;

            while col < cells.len() {
                let cell = &cells[col];

                let background = if cell.inverse() {
                    ansi_color(cell.fgcolor(), true)
                } else {
                    ansi_color(cell.bgcolor(), false)
                };

                let start = col;
                col += 1;

                // Merge adjacent cells of the same background.
                while col < cells.len() {
                    let next = &cells[col];

                    let next_bg = if next.inverse() {
                        ansi_color(next.fgcolor(), true)
                    } else {
                        ansi_color(next.bgcolor(), false)
                    };

                    if next_bg != background {
                        break;
                    }

                    col += 1;
                }

                if background == hex_color(0x121417) {
                    continue;
                }

                let area = RECT {
                    left: left + start as i32 * metrics.cell_width,
                    top: y,
                    right: left + col as i32 * metrics.cell_width,
                    bottom: y + metrics.cell_height,
                };

                let brush = CreateSolidBrush(background);
                FillRect(hdc, &area, brush);
                let _ = DeleteObject(brush);
            }
        }

        if let Some(selection) = selection {
            let brush = CreateSolidBrush(hex_color(0x365D87));

            for (row, cells) in frame.cells.iter().enumerate() {
                for col in 0..cells.len() {
                    if !selection.contains(row as u16, col as u16) {
                        continue;
                    }

                    let x = left + col as i32 * metrics.cell_width;
                    let y = top + row as i32 * metrics.cell_height;

                    let area = RECT {
                        left: x,
                        top: y,
                        right: x + metrics.cell_width,
                        bottom: y + metrics.cell_height,
                    };

                    FillRect(hdc, &area, brush);
                }
            }

            let _ = DeleteObject(brush);
        }

        // Pass 2: glyphs at terminal cell coordinates.
        let mut last_style = usize::MAX;

        for (row, cells) in frame.cells.iter().enumerate() {
            let y = top + row as i32 * metrics.cell_height;

            if y >= rect.bottom {
                break;
            }

            for (col, cell) in cells.iter().enumerate() {
                if cell.is_wide_continuation() {
                    continue;
                }

                let text = cell.contents();

                if text.is_empty() {
                    continue;
                }

                let foreground = if cell.inverse() {
                    ansi_color(cell.bgcolor(), false)
                } else {
                    ansi_color(cell.fgcolor(), true)
                };

                let style = usize::from(cell.bold())
                    | (usize::from(cell.italic()) << 1)
                    | (usize::from(cell.underline()) << 2);

                if style != last_style {
                    SelectObject(hdc, fonts[style]);
                    last_style = style;
                }

                SetTextColor(
                    hdc,
                    if selection.is_some_and(|s| s.contains(row as u16, col as u16)) {
                        hex_color(0xFFFFFF)
                    } else {
                        foreground
                    },
                );

                let x = left + col as i32 * metrics.cell_width;
                let wide: Vec<u16> = text.encode_utf16().collect();

                let _ = TextOutW(hdc, x, y, &wide);
            }
        }

        SelectObject(hdc, font);

        for styled in fonts {
            let _ = DeleteObject(styled);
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

            let y = if frame
                .cells
                .iter()
                .flatten()
                .all(|cell| cell.contents().is_empty())
            {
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
