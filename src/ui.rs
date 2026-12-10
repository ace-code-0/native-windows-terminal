use windows::Win32::{Foundation::HWND, UI::HiDpi::GetDpiForWindow};

#[derive(Clone, Copy)]
pub struct Dpi(u32);

impl Default for Dpi {
    fn default() -> Self {
        Self(96)
    }
}

impl Dpi {
    pub fn for_window(hwnd: HWND) -> Self {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        Self(if dpi == 0 { 96 } else { dpi })
    }

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn px(self, dip: i32) -> i32 {
        let value = i64::from(dip) * i64::from(self.0);
        ((value + 48 * value.signum()) / 96) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_dimensions() {
        assert_eq!(Dpi(96).px(40), 40);
        assert_eq!(Dpi(120).px(40), 50);
        assert_eq!(Dpi(144).px(40), 60);
        assert_eq!(Dpi(192).px(40), 80);
        assert_eq!(Dpi(144).px(-17), -26);
    }
}
