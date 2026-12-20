//! What the mouse wheel does for a program that takes over the screen (vim, less, Claude Code…).
//! Pure, so it is tested without AppKit.

use alacritty_terminal::term::TermMode;

/// Does the running program want the wheel instead of PotterDeck's own scrollback?
/// Yes when it asked for mouse reports, or when it is on the alternate screen with "alternate scroll"
/// (the terminal default), where the wheel stands for the arrow keys.
pub fn wants_wheel(mode: TermMode) -> bool {
    mode.intersects(TermMode::MOUSE_MODE) || (mode.contains(TermMode::ALT_SCREEN) && mode.contains(TermMode::ALTERNATE_SCROLL))
}

/// Bytes for `lines` wheel ticks (positive = up), or `None` when the wheel should scroll the history.
/// `column` and `line` are zero-based cells under the pointer.
pub fn wheel_bytes(mode: TermMode, lines: i32, column: usize, line: usize, option: bool, control: bool) -> Option<Vec<u8>> {
    if lines == 0 || !wants_wheel(mode) {
        return None;
    }
    let up = lines > 0;
    let ticks = lines.unsigned_abs() as usize;
    let mut bytes = Vec::new();
    if mode.intersects(TermMode::MOUSE_MODE) {
        let button = if up { 64u8 } else { 65 } + 8 * u8::from(option) + 16 * u8::from(control);
        for _ in 0..ticks {
            if mode.contains(TermMode::SGR_MOUSE) {
                bytes.extend(format!("\x1b[<{button};{};{}M", column + 1, line + 1).into_bytes());
            } else if column < 223 && line < 223 {
                // The old X10/normal encoding: one byte per value, so it stops at 223.
                bytes.extend([0x1b, b'[', b'M', 32 + button, 32 + column as u8 + 1, 32 + line as u8 + 1]);
            }
        }
        return Some(bytes);
    }
    let arrow = match (up, mode.contains(TermMode::APP_CURSOR)) {
        (true, false) => b"\x1b[A",
        (true, true) => b"\x1bOA",
        (false, false) => b"\x1b[B",
        (false, true) => b"\x1bOB",
    };
    for _ in 0..ticks {
        bytes.extend(arrow);
    }
    Some(bytes)
}
