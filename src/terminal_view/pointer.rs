//! Convert mouse input into local selection or Fresh's SGR mouse protocol.
use super::{INSET, TerminalView};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::TermMode;
use objc2::DefinedClass;
use objc2_app_kit::{NSEvent, NSEventModifierFlags};

impl TerminalView {
    pub(super) fn select(&self, event: &NSEvent, kind: Option<SelectionType>) {
        let Some(session) = self.session() else {
            return;
        };
        let state = self.ivars();
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        let x = (point.x - INSET) / state.cell_width.get();
        let y = (point.y - INSET) / state.cell_height.get();
        let size = state.size.get();
        let line = (y.floor() as usize).min(usize::from(size.rows - 1));
        let column = (x.floor() as usize).min(usize::from(size.columns - 1));
        let side = if x >= f64::from(size.columns) || x.fract() >= 0.5 {
            Side::Right
        } else {
            Side::Left
        };
        session.select(Point::new(line, Column(column)), side, kind);
        self.setNeedsDisplay(true);
    }

    pub(super) fn report_editor_mouse(&self, event: &NSEvent, button: u8, suffix: char) -> bool {
        if !self.ivars().editor || event.modifierFlags().contains(NSEventModifierFlags::Shift) {
            return false;
        }
        let Some(session) = self.session() else {
            return false;
        };
        let mode = *session.terminal.lock().mode();
        if !mode.contains(TermMode::SGR_MOUSE) || !mode.intersects(TermMode::MOUSE_MODE) {
            return false;
        }
        if button == 32 && !mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) {
            return true;
        }
        let state = self.ivars();
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        let size = state.size.get();
        let column =
            (((point.x - INSET) / state.cell_width.get()) as usize).min(usize::from(size.columns - 1));
        let line =
            (((point.y - INSET) / state.cell_height.get()) as usize).min(usize::from(size.rows - 1));
        let flags = event.modifierFlags();
        let button = button
            + 8 * u8::from(flags.contains(NSEventModifierFlags::Option))
            + 16 * u8::from(flags.contains(NSEventModifierFlags::Control));
        session.write(format!("\x1b[<{button};{};{}{suffix}", column + 1, line + 1).into_bytes());
        true
    }
}
