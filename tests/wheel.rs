//! La rueda con programas de pantalla completa (vim, less, Claude Code).
use alacritty_terminal::term::TermMode;
use potterdeck::wheel::{wants_wheel, wheel_bytes};

#[test]
fn a_plain_shell_keeps_the_wheel_for_its_own_history() {
    let shell = TermMode::default() & !TermMode::ALTERNATE_SCROLL;
    assert!(!wants_wheel(shell));
    assert_eq!(wheel_bytes(shell, 3, 0, 0, false, false), None);
    // ALTERNATE_SCROLL solo cuenta en la pantalla alterna.
    assert!(!wants_wheel(TermMode::ALTERNATE_SCROLL));
}

#[test]
fn a_program_with_mouse_reporting_gets_sgr_wheel_events_at_the_pointer() {
    let mode = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
    assert_eq!(wheel_bytes(mode, 2, 9, 4, false, false).unwrap(), b"\x1b[<64;10;5M\x1b[<64;10;5M");
    assert_eq!(wheel_bytes(mode, -1, 0, 0, false, false).unwrap(), b"\x1b[<65;1;1M");
    assert_eq!(wheel_bytes(mode, 1, 0, 0, true, true).unwrap(), b"\x1b[<88;1;1M", "Option suma 8 y Control 16");
}

#[test]
fn mouse_reporting_without_sgr_uses_the_old_encoding_and_stops_past_the_limit() {
    let mode = TermMode::MOUSE_REPORT_CLICK;
    assert_eq!(wheel_bytes(mode, 1, 0, 0, false, false).unwrap(), [0x1b, b'[', b'M', 96, 33, 33]);
    assert_eq!(wheel_bytes(mode, 1, 300, 0, false, false).unwrap(), b"", "sin cabida: no se envía nada, pero tampoco se desplaza");
}

#[test]
fn the_alternate_screen_turns_the_wheel_into_arrow_keys() {
    let mode = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL;
    assert!(wants_wheel(mode));
    assert_eq!(wheel_bytes(mode, 2, 0, 0, false, false).unwrap(), b"\x1b[A\x1b[A");
    assert_eq!(wheel_bytes(mode, -1, 0, 0, false, false).unwrap(), b"\x1b[B");
    assert_eq!(wheel_bytes(mode | TermMode::APP_CURSOR, 1, 0, 0, false, false).unwrap(), b"\x1bOA");
}

#[test]
fn mouse_reporting_wins_over_alternate_scroll_and_no_ticks_sends_nothing() {
    let mode = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL | TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
    assert!(wheel_bytes(mode, 1, 0, 0, false, false).unwrap().starts_with(b"\x1b[<64"));
    assert_eq!(wheel_bytes(mode, 0, 0, 0, false, false), None);
}

// ---- clics, arrastres y movimiento ----
use potterdeck::wheel::{Report, report_policy, sgr_report};

#[test]
fn clicks_reach_a_program_that_asked_for_the_mouse_and_stay_local_otherwise() {
    let none = TermMode::default() & !TermMode::MOUSE_MODE;
    assert_eq!(report_policy(none, 0), Report::Handle);
    let click = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
    assert_eq!(report_policy(click, 0), Report::Send);
    assert_eq!(report_policy(click, 2), Report::Send);
    // Pidió ratón pero sin SGR: no sabemos codificarlo, así que sigue la selección local.
    assert_eq!(report_policy(TermMode::MOUSE_REPORT_CLICK, 0), Report::Handle);
}

#[test]
fn drags_and_motion_need_their_own_tracking_mode() {
    let click = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
    assert_eq!(report_policy(click, 32), Report::Swallow, "arrastrar sin pedirlo no debe seleccionar texto");
    let drag = click | TermMode::MOUSE_DRAG;
    assert_eq!(report_policy(drag, 32), Report::Send);
    assert_eq!(report_policy(drag, 35), Report::Handle);
    let motion = click | TermMode::MOUSE_MOTION;
    assert_eq!(report_policy(motion, 35), Report::Send);
    assert_eq!(report_policy(motion, 34), Report::Send);
}

#[test]
fn sgr_reports_carry_cell_buttons_modifiers_and_release() {
    assert_eq!(sgr_report(0, 9, 4, false, false, false), b"\x1b[<0;10;5M");
    assert_eq!(sgr_report(0, 9, 4, false, false, true), b"\x1b[<0;10;5m");
    assert_eq!(sgr_report(2, 0, 0, true, true, false), b"\x1b[<26;1;1M");
}
