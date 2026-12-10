use std::ops::Range;

pub(super) fn visible_range(
    len: usize,
    active: usize,
    previous_start: usize,
    budget: i32,
    minimum: i32,
    gap: i32,
) -> Range<usize> {
    let count = (((budget.max(0) + gap) / (minimum + gap)) as usize).min(len);

    if count == 0 {
        return 0..0;
    }

    let mut start = previous_start.min(len - count);

    if active < start {
        start = active;
    } else if active >= start + count {
        start = active + 1 - count;
    }

    start..start + count
}

pub(super) fn fit_widths(preferred: &[i32], budget: i32, minimum: i32, gap: i32) -> Vec<i32> {
    if preferred.is_empty() {
        return Vec::new();
    }

    let available = i64::from(budget) - i64::from(gap) * (preferred.len() - 1) as i64;

    if available < i64::from(minimum) * preferred.len() as i64 {
        return Vec::new();
    }

    let mut low = minimum;
    let mut high = *preferred.iter().max().unwrap();

    while low < high {
        let mid = low + (high - low + 1) / 2;
        let total: i64 = preferred.iter().map(|&w| i64::from(w.min(mid))).sum();

        if total <= available {
            low = mid;
        } else {
            high = mid - 1;
        }
    }

    preferred.iter().map(|&w| w.min(low)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_stretch_tabs() {
        assert_eq!(fit_widths(&[100, 200], 800, 56, 2), vec![100, 200]);
    }

    #[test]
    fn shrink_without_overflow() {
        let widths = fit_widths(&[100, 200, 260], 300, 56, 2);
        assert_eq!(widths.len(), 3);
        assert!(widths.iter().all(|&w| w >= 56));
        assert!(widths.iter().sum::<i32>() + 4 <= 300);
    }

    #[test]
    fn active_tab_stays_visible() {
        assert_eq!(visible_range(10, 8, 0, 172, 56, 2), 6..9);
        assert_eq!(visible_range(10, 7, 6, 172, 56, 2), 6..9);
    }

    #[test]
    fn insufficient_space() {
        assert!(fit_widths(&[100, 200], 100, 56, 2).is_empty());
        assert_eq!(visible_range(5, 0, 0, 20, 56, 2), 0..0);
    }
}
