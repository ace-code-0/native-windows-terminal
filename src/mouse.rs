use vt100::{MouseProtocolEncoding as Encoding, MouseProtocolMode as Mode};

use crate::tabs::TabId;

#[derive(Clone, Copy)]
pub enum Event {
    Press(u8),
    Release(u8),
    Move(Option<u8>),
    Wheel(bool),
}

#[derive(Clone, Copy)]
pub struct Capture {
    pub id: TabId,
    pub button: u8,
    pub cell: (u16, u16),
}

pub fn encode(
    mode: Mode,
    encoding: Encoding,
    event: Event,
    cell: (u16, u16),
    modifiers: u8,
) -> Option<Vec<u8>> {
    if mode == Mode::None {
        return None;
    }

    let code = match event {
        Event::Press(button) => button,

        Event::Release(button) => {
            if mode == Mode::Press {
                return None;
            }

            if encoding == Encoding::Sgr { button } else { 3 }
        }

        Event::Move(button) => {
            if mode != Mode::AnyMotion && !(mode == Mode::ButtonMotion && button.is_some()) {
                return None;
            }

            32 + button.unwrap_or(3)
        }

        Event::Wheel(up) => {
            if up {
                64
            } else {
                65
            }
        }
    } | modifiers;

    let x = u32::from(cell.1) + 1;
    let y = u32::from(cell.0) + 1;

    match encoding {
        Encoding::Sgr => {
            let suffix = if matches!(event, Event::Release(_)) {
                'm'
            } else {
                'M'
            };

            Some(format!("\x1b[<{code};{x};{y}{suffix}").into_bytes())
        }

        Encoding::Default => Some(vec![
            0x1b,
            b'[',
            b'M',
            code + 32,
            u8::try_from(x + 32).ok()?,
            u8::try_from(y + 32).ok()?,
        ]),

        Encoding::Utf8 => {
            let mut result = b"\x1b[M".to_vec();

            for value in [u32::from(code) + 32, x + 32, y + 32] {
                let mut buffer = [0u8; 4];
                let character = char::from_u32(value)?;
                result.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
            }

            Some(result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sgr_button_drag() {
        let mode = Mode::ButtonMotion;
        let encoding = Encoding::Sgr;

        assert_eq!(
            encode(mode, encoding, Event::Press(0), (2, 4), 0),
            Some(b"\x1b[<0;5;3M".to_vec())
        );

        assert_eq!(
            encode(mode, encoding, Event::Move(Some(0)), (2, 6), 0),
            Some(b"\x1b[<32;7;3M".to_vec())
        );

        assert_eq!(
            encode(mode, encoding, Event::Release(0), (2, 6), 0),
            Some(b"\x1b[<0;7;3m".to_vec())
        );
    }

    #[test]
    fn disabled_mouse_preserves_selection() {
        assert!(encode(Mode::None, Encoding::Sgr, Event::Press(0), (0, 0), 0,).is_none());
    }
}
