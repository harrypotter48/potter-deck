//! Kitty keyboard protocol: encode a key event for a program that asked for it.
//! Pure on purpose, so it can be tested without a window.
use alacritty_terminal::term::TermMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    /// A text key, as its unshifted code point.
    Char(char),
    Enter,
    Tab,
    Backspace,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    /// A modifier pressed or released on its own (Kitty code point).
    Modifier(u32),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

impl Mods {
    fn field(self) -> u32 {
        1 + u32::from(self.shift) + 2 * u32::from(self.alt) + 4 * u32::from(self.ctrl)
    }
    fn any(self) -> bool {
        self.shift || self.alt || self.ctrl
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Press,
    Repeat,
    Release,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Encoded {
    /// The protocol does not apply: use the classic encoding.
    Classic,
    /// Send these bytes.
    Send(Vec<u8>),
    /// Send nothing.
    Nothing,
}

/// Whether the running program asked for any mode that changes the encoding.
pub fn active(mode: TermMode) -> bool {
    mode.intersects(TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::REPORT_EVENT_TYPES)
}

/// `shifted` is the character the key types with Shift held (used by mode 4).
pub fn encode(key: Key, mods: Mods, phase: Phase, shifted: Option<char>, mode: TermMode) -> Encoded {
    let all = mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
    let disambiguate = mode.contains(TermMode::DISAMBIGUATE_ESC_CODES);
    let events = mode.contains(TermMode::REPORT_EVENT_TYPES);
    if !all && !disambiguate {
        return if phase == Phase::Release { Encoded::Nothing } else { Encoded::Classic };
    }
    let phase = if phase == Phase::Repeat && !events { Phase::Press } else { phase };
    if phase == Phase::Release && !events {
        return Encoded::Nothing;
    }
    let classic_text_or_editing = matches!(key, Key::Char(_) | Key::Enter | Key::Tab | Key::Backspace);
    if phase == Phase::Release && classic_text_or_editing && !all {
        return Encoded::Nothing;
    }
    if let Key::Modifier(code) = key {
        return if all && events {
            Encoded::Send(csi_u(code, mods, phase, events, None))
        } else {
            Encoded::Nothing
        };
    }

    let plain_press = phase == Phase::Press && !mods.any();
    let navigation = match key {
        Key::Up => Some(('A', 1)),
        Key::Down => Some(('B', 1)),
        Key::Right => Some(('C', 1)),
        Key::Left => Some(('D', 1)),
        Key::Home => Some(('H', 1)),
        Key::End => Some(('F', 1)),
        Key::PageUp => Some(('~', 5)),
        Key::PageDown => Some(('~', 6)),
        Key::Delete => Some(('~', 3)),
        _ => None,
    };
    if let Some((end, number)) = navigation {
        if plain_press && !all {
            return Encoded::Classic;
        }
        return Encoded::Send(navigation_sequence(end, number, mods, phase, events));
    }

    let code = match key {
        Key::Char(c) => c as u32,
        Key::Enter => 13,
        Key::Tab => 9,
        Key::Backspace => 127,
        Key::Escape => 27,
        _ => return Encoded::Classic,
    };
    if !all {
        let reported = match key {
            Key::Escape => true,
            Key::Char(_) => mods.ctrl || mods.alt,
            _ => mods.any(),
        };
        // Ctrl+J is the classic newline many programs fall back to.
        let ctrl_j = key == Key::Char('j') && mods == Mods { ctrl: true, ..Mods::default() };
        if !reported || ctrl_j {
            return Encoded::Classic;
        }
    }
    let alternate = if mode.contains(TermMode::REPORT_ALTERNATE_KEYS) && mods.shift { shifted } else { None };
    Encoded::Send(csi_u(code, mods, phase, events, alternate))
}

fn field(mods: Mods, phase: Phase, events: bool) -> String {
    let event = match phase {
        Phase::Press => 1,
        Phase::Repeat => 2,
        Phase::Release => 3,
    };
    match (mods.any(), events && event != 1) {
        (false, false) => String::new(),
        (_, false) => mods.field().to_string(),
        (_, true) => format!("{}:{event}", mods.field()),
    }
}

fn csi_u(code: u32, mods: Mods, phase: Phase, events: bool, shifted: Option<char>) -> Vec<u8> {
    let key = match shifted {
        Some(c) if c as u32 != code => format!("{code}:{}", c as u32),
        _ => code.to_string(),
    };
    let tail = field(mods, phase, events);
    if tail.is_empty() {
        format!("\x1b[{key}u").into_bytes()
    } else {
        format!("\x1b[{key};{tail}u").into_bytes()
    }
}

fn navigation_sequence(end: char, number: u32, mods: Mods, phase: Phase, events: bool) -> Vec<u8> {
    let tail = field(mods, phase, events);
    let number = if end == '~' { number.to_string() } else if tail.is_empty() { String::new() } else { "1".into() };
    if tail.is_empty() {
        format!("\x1b[{number}{end}").into_bytes()
    } else {
        format!("\x1b[{number};{tail}{end}").into_bytes()
    }
}
