use std::{
    ops::Range,
    time::{Duration, Instant},
};

use windows::Win32::Foundation::RECT;

use super::{TabRects, TabStrip};

const HOLD: Duration = Duration::from_millis(1000);
const TRANSITION: Duration = Duration::from_millis(180);

pub(super) struct Animation {
    started: Instant,
    tabs: Vec<TabRects>,
    new_button: RECT,
    hidden: RECT,
    right_limit: i32,
    visible: Range<usize>,
}

fn interpolate(from: i32, to: i32, t: f64) -> i32 {
    (f64::from(from) + (f64::from(to) - f64::from(from)) * t).round() as i32
}

fn interpolate_rect(from: RECT, to: RECT, t: f64) -> RECT {
    RECT {
        left: interpolate(from.left, to.left, t),
        top: interpolate(from.top, to.top, t),
        right: interpolate(from.right, to.right, t),
        bottom: interpolate(from.bottom, to.bottom, t),
    }
}

fn visible(rect: RECT) -> bool {
    rect.right > rect.left && rect.bottom > rect.top
}

impl TabStrip {
    pub fn tick_closing(&mut self, now: Instant) -> bool {
        if self.closing && now.saturating_duration_since(self.closing_since) >= HOLD {
            self.closing = false;

            self.close_animation = Some(Animation {
                started: now,
                tabs: self.cached_tabs.clone(),
                new_button: self.cached_new_btn,
                hidden: self.cached_hidden,
                right_limit: self.strip_right_limit,
                visible: self.visible.clone(),
            });
        }

        self.close_animation.is_some()
    }

    pub(super) fn apply_close_animation(&mut self, now: Instant) {
        let Some(animation) = self.close_animation.as_ref() else {
            return;
        };

        let elapsed = now.saturating_duration_since(animation.started);

        // Visibility changes use the final layout immediately.
        if elapsed >= TRANSITION
            || animation.visible != self.visible
            || animation.tabs.len() != self.cached_tabs.len()
            || visible(animation.hidden) != visible(self.cached_hidden)
        {
            self.close_animation = None;
            return;
        }

        let progress = elapsed.as_secs_f64() / TRANSITION.as_secs_f64();
        let t = 1.0 - (1.0 - progress).powi(3);

        for (slot, previous) in self.cached_tabs.iter_mut().zip(&animation.tabs) {
            slot.bounds = interpolate_rect(previous.bounds, slot.bounds, t);

            if let (Some(from), Some(to)) = (previous.close_btn, slot.close_btn) {
                slot.close_btn = Some(interpolate_rect(from, to, t));
            }
        }

        self.cached_new_btn = interpolate_rect(animation.new_button, self.cached_new_btn, t);

        self.cached_hidden = interpolate_rect(animation.hidden, self.cached_hidden, t);

        self.strip_right_limit = interpolate(animation.right_limit, self.strip_right_limit, t);
    }
}

impl TabStrip {
    pub fn hold_closing(&mut self, now: Instant) {
        if self.close_animation.take().is_some() {
            self.closing = true;
        }

        if self.closing {
            self.closing_since = now;
        }
    }
}
