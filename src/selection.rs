use crate::session::Frame;

pub type CellPosition = (u16, u16);

#[derive(Clone, Copy)]
pub struct Selection {
    pub tab: u64,
    pub anchor: CellPosition,
    pub end: CellPosition,
}

impl Selection {
    pub fn bounds(self) -> (CellPosition, CellPosition) {
        (self.anchor.min(self.end), self.anchor.max(self.end))
    }

    pub fn contains(self, row: u16, col: u16) -> bool {
        let (start, end) = self.bounds();

        self.anchor != self.end && (row, col) >= start && (row, col) <= end
    }

    pub fn normalized(self, frame: &Frame) -> Self {
        if self.anchor == self.end {
            return self;
        }

        let (mut start, mut end) = self.bounds();

        let cell = |pos: CellPosition| {
            frame
                .cells
                .get(pos.0 as usize)
                .and_then(|row| row.get(pos.1 as usize))
        };

        // Never start inside a wide character.
        if cell(start).is_some_and(|c| c.is_wide_continuation()) {
            start.1 = start.1.saturating_sub(1);
        }

        // Never end halfway through a wide character.
        let next = (end.0, end.1.saturating_add(1));

        if cell(next).is_some_and(|c| c.is_wide_continuation()) {
            end = next;
        }

        Self {
            tab: self.tab,
            anchor: start,
            end,
        }
    }

    pub fn text(self, frame: &Frame) -> String {
        let selection = self.normalized(frame);
        if self.anchor == self.end {
            return String::new();
        }

        let (start, end) = selection.bounds();
        let mut lines = Vec::new();

        for (row, cells) in frame.cells.iter().enumerate() {
            let row = row as u16;

            if row < start.0 || row > end.0 {
                continue;
            }

            let mut line = String::new();

            for (col, cell) in cells.iter().enumerate() {
                if !selection.contains(row, col as u16) {
                    continue;
                }

                if cell.is_wide_continuation() {
                    continue;
                }

                let text = cell.contents();

                if text.is_empty() {
                    line.push(' ');
                } else {
                    line.push_str(&text);
                }
            }

            lines.push(line.trim_end_matches(' ').to_owned());
        }

        lines.join("\r\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_selection() {
        let selection = Selection {
            tab: 1,
            anchor: (2, 5),
            end: (1, 3),
        };

        assert!(selection.contains(1, 3));
        assert!(selection.contains(2, 5));
        assert!(!selection.contains(1, 2));
        assert!(!selection.contains(2, 6));
    }
}
