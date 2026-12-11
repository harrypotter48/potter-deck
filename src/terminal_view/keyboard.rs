//! Encode AppKit key events as terminal input.
use alacritty_terminal::term::TermMode;
use objc2_app_kit::{NSEvent, NSEventModifierFlags};

pub(super) fn key_bytes(event: &NSEvent, mode: TermMode) -> Option<Vec<u8>> {
    let flags = event.modifierFlags();
    if flags.contains(NSEventModifierFlags::Command) {
        return None;
    }
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    let cursor = |normal, application| if app_cursor { application } else { normal };
    let modifier = 1
        + u8::from(flags.contains(NSEventModifierFlags::Shift))
        + 2 * u8::from(flags.contains(NSEventModifierFlags::Option))
        + 4 * u8::from(flags.contains(NSEventModifierFlags::Control));
    if modifier > 1 {
        let direction = match event.keyCode() {
            115 => 'H',
            119 => 'F',
            123 => 'D',
            124 => 'C',
            125 => 'B',
            126 => 'A',
            _ => '\0',
        };
        if direction != '\0' {
            return Some(format!("\x1b[1;{modifier}{direction}").into_bytes());
        }
    }
    let special = match event.keyCode() {
        36 | 76 => "\r",
        48 if flags.contains(NSEventModifierFlags::Shift) => "\x1b[Z",
        48 => "\t",
        51 => "\x7f",
        53 => "\x1b",
        115 => cursor("\x1b[H", "\x1bOH"),
        119 => cursor("\x1b[F", "\x1bOF"),
        116 => "\x1b[5~",
        121 => "\x1b[6~",
        117 => "\x1b[3~",
        123 => cursor("\x1b[D", "\x1bOD"),
        124 => cursor("\x1b[C", "\x1bOC"),
        125 => cursor("\x1b[B", "\x1bOB"),
        126 => cursor("\x1b[A", "\x1bOA"),
        _ => "",
    };
    if !special.is_empty() {
        return Some(special.as_bytes().to_vec());
    }
    if flags.contains(NSEventModifierFlags::Control) {
        let text = event.charactersIgnoringModifiers()?.to_string();
        if let [byte] = text.as_bytes() {
            let code = match *byte {
                b' ' => 0,
                b'a'..=b'z' => byte - b'a' + 1,
                b'@'..=b'_' => byte & 0x1f,
                b'?' => 0x7f,
                _ => return None,
            };
            return Some(vec![code]);
        }
    }
    event.characters().map(|text| text.to_string().into_bytes())
}
