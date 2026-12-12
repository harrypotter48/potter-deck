// Acceptance scenarios for 008-kitty-keyboard: the pure encoder.
use alacritty_terminal::term::TermMode;
use potterdeck::kitty::{Encoded, Key, Mods, Phase, active, encode};

const NONE: Mods = Mods { shift: false, alt: false, ctrl: false };
const SHIFT: Mods = Mods { shift: true, ..NONE };
const CTRL: Mods = Mods { ctrl: true, ..NONE };
const ALT: Mods = Mods { alt: true, ..NONE };
const D: TermMode = TermMode::DISAMBIGUATE_ESC_CODES;

fn sent(key: Key, mods: Mods, phase: Phase, mode: TermMode) -> String {
    match encode(key, mods, phase, None, mode) {
        Encoded::Send(bytes) => String::from_utf8(bytes).unwrap().replace('\x1b', "^["),
        other => format!("{other:?}"),
    }
}

#[test]
fn without_modes_nothing_changes() {
    // RF-8, INV-1
    let none = TermMode::empty();
    assert!(!active(none));
    for key in [Key::Enter, Key::Tab, Key::Escape, Key::Char('a'), Key::Up] {
        for mods in [NONE, SHIFT, CTRL, ALT] {
            assert_eq!(encode(key, mods, Phase::Press, None, none), Encoded::Classic);
        }
    }
    assert_eq!(encode(Key::Enter, SHIFT, Phase::Release, None, none), Encoded::Nothing);
}

#[test]
fn disambiguate_separates_shift_enter_from_enter() {
    // RF-3, aceptación 2
    assert_eq!(sent(Key::Enter, SHIFT, Phase::Press, D), "^[[13;2u");
    assert_eq!(sent(Key::Enter, ALT, Phase::Press, D), "^[[13;3u");
    assert_eq!(sent(Key::Enter, CTRL, Phase::Press, D), "^[[13;5u");
    assert_eq!(sent(Key::Enter, NONE, Phase::Press, D), "Classic");
    assert_eq!(sent(Key::Tab, SHIFT, Phase::Press, D), "^[[9;2u");
    assert_eq!(sent(Key::Escape, NONE, Phase::Press, D), "^[[27u");
    assert_eq!(sent(Key::Char('c'), CTRL, Phase::Press, D), "^[[99;5u");
    assert_eq!(sent(Key::Char('a'), NONE, Phase::Press, D), "Classic");
    assert_eq!(sent(Key::Char('A'.to_ascii_lowercase()), SHIFT, Phase::Press, D), "Classic");
}

#[test]
fn ctrl_j_stays_a_newline_and_arrows_keep_their_form() {
    // RF-3, RF-10
    assert_eq!(sent(Key::Char('j'), CTRL, Phase::Press, D), "Classic");
    assert_eq!(sent(Key::Up, NONE, Phase::Press, D), "Classic");
    assert_eq!(sent(Key::Up, SHIFT, Phase::Press, D), "^[[1;2A");
    assert_eq!(sent(Key::Delete, CTRL, Phase::Press, D), "^[[3;5~");
}

#[test]
fn event_types_report_repeat_and_release() {
    // RF-4, aceptación 4
    let mode = D | TermMode::REPORT_EVENT_TYPES;
    assert_eq!(sent(Key::Escape, NONE, Phase::Release, mode), "^[[27;1:3u");
    assert_eq!(sent(Key::Enter, SHIFT, Phase::Repeat, mode), "^[[13;2:2u");
    assert_eq!(sent(Key::Up, NONE, Phase::Release, mode), "^[[1;1:3A");
    // Releasing a text key is silent unless every key is reported.
    assert_eq!(sent(Key::Char('a'), NONE, Phase::Release, mode), "Nothing");
    // Without mode 2 releases never go out.
    assert_eq!(sent(Key::Escape, NONE, Phase::Release, D), "Nothing");
    assert_eq!(sent(Key::Enter, SHIFT, Phase::Repeat, D), "^[[13;2u");
}

#[test]
fn alternate_keys_and_all_keys() {
    // RF-5, RF-6
    let alternate = D | TermMode::REPORT_ALTERNATE_KEYS;
    let shifted = encode(Key::Char('a'), CTRL, Phase::Press, Some('A'), alternate);
    assert_eq!(shifted, Encoded::Send(b"\x1b[97;5u".to_vec()));
    let with_shift = Mods { shift: true, ctrl: true, alt: false };
    let shifted = encode(Key::Char('a'), with_shift, Phase::Press, Some('A'), alternate);
    assert_eq!(shifted, Encoded::Send(b"\x1b[97:65;6u".to_vec()));

    let all = TermMode::REPORT_ALL_KEYS_AS_ESC;
    assert_eq!(sent(Key::Char('a'), NONE, Phase::Press, all), "^[[97u");
    assert_eq!(sent(Key::Enter, NONE, Phase::Press, all), "^[[13u");
    assert_eq!(sent(Key::Up, NONE, Phase::Press, all), "^[[A");
    let both = all | TermMode::REPORT_EVENT_TYPES;
    assert_eq!(sent(Key::Modifier(57441), SHIFT, Phase::Press, both), "^[[57441;2u");
    assert_eq!(sent(Key::Modifier(57441), NONE, Phase::Release, both), "^[[57441;1:3u");
    assert_eq!(sent(Key::Modifier(57441), SHIFT, Phase::Press, D), "Nothing");
}
