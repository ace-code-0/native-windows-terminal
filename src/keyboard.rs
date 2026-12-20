#[derive(Clone, Copy, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

impl Modifiers {
    fn parameter(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.ctrl)
    }
}

pub fn encode(key: usize, modifiers: Modifiers, application_cursor: bool) -> Option<Vec<u8>> {
    let parameter = modifiers.parameter();

    let cursor_key = match key {
        0x25 => Some('D'),
        0x26 => Some('A'),
        0x27 => Some('C'),
        0x28 => Some('B'),
        0x24 => Some('H'),
        0x23 => Some('F'),
        _ => None,
    };

    if let Some(suffix) = cursor_key {
        let sequence = if parameter != 1 {
            format!("\x1b[1;{parameter}{suffix}")
        } else if application_cursor {
            format!("\x1bO{suffix}")
        } else {
            format!("\x1b[{suffix}")
        };

        return Some(sequence.into_bytes());
    }

    let function_key = match key {
        0x70 => Some('P'),
        0x71 => Some('Q'),
        0x72 => Some('R'),
        0x73 => Some('S'),
        _ => None,
    };

    if let Some(suffix) = function_key {
        return Some(
            if parameter == 1 {
                format!("\x1bO{suffix}")
            } else {
                format!("\x1b[1;{parameter}{suffix}")
            }
            .into_bytes(),
        );
    }

    let number = match key {
        0x2D => 2,
        0x2E => 3,
        0x21 => 5,
        0x22 => 6,
        0x74 => 15,
        0x75 => 17,
        0x76 => 18,
        0x77 => 19,
        0x78 => 20,
        0x79 => 21,
        0x7A => 23,
        0x7B => 24,
        _ => return None,
    };

    Some(
        if parameter == 1 {
            format!("\x1b[{number}~")
        } else {
            format!("\x1b[{number};{parameter}~")
        }
        .into_bytes(),
    )
}

pub fn encode_paste(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");

    if !bracketed {
        return text.into_bytes();
    }

    // Prevent embedded sequences from terminating the paste wrapper.

    let text = text.replace("\x1b[200~", "").replace("\x1b[201~", "");

    let mut result = b"\x1b[200~".to_vec();

    result.extend_from_slice(text.as_bytes());
    result.extend_from_slice(b"\x1b[201~");

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_cursor() {
        assert_eq!(
            encode(0x26, Modifiers::default(), false),
            Some(b"\x1b[A".to_vec())
        );
    }

    #[test]
    fn application_cursor() {
        assert_eq!(
            encode(0x26, Modifiers::default(), true),
            Some(b"\x1bOA".to_vec())
        );
    }

    #[test]
    fn ctrl_right() {
        let modifiers = Modifiers {
            ctrl: true,
            ..Default::default()
        };

        assert_eq!(encode(0x27, modifiers, false), Some(b"\x1b[1;5C".to_vec()));
    }

    #[test]
    fn function_keys() {
        assert_eq!(
            encode(0x70, Modifiers::default(), false),
            Some(b"\x1bOP".to_vec())
        );

        assert_eq!(
            encode(0x7B, Modifiers::default(), false),
            Some(b"\x1b[24~".to_vec())
        );
    }

    #[test]
    fn bracketed_paste() {
        assert_eq!(
            encode_paste("one\r\ntwo", true),
            b"\x1b[200~one\rtwo\x1b[201~".to_vec()
        );
    }

    #[test]
    fn normal_paste() {
        assert_eq!(encode_paste("one\r\ntwo", false), b"one\rtwo".to_vec());
    }
}
