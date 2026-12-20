//! Convert mouse input into local selection or Fresh's SGR mouse protocol.
use super::{INSET, TerminalView};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::SelectionType;
use objc2::DefinedClass;
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSCursor, NSEvent, NSEventModifierFlags, NSTrackingArea, NSTrackingAreaOptions, NSWorkspace};
use potterdeck::session::Links;
use objc2_foundation::{NSString, NSURL};

impl TerminalView {
    /// The cell under the mouse, as a viewport line and column, with which half of the cell it is.
    fn cell_at(&self, event: &NSEvent) -> (Point<usize>, Side) {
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
        (Point::new(line, Column(column)), side)
    }

    pub(super) fn select(&self, event: &NSEvent, kind: Option<SelectionType>) {
        let Some(session) = self.session() else {
            return;
        };
        let (cell, side) = self.cell_at(event);
        session.select(cell, side, kind);
        self.setNeedsDisplay(true);
    }

    /// `⌘`+click on a link opens it. Returns whether it did, so the click is not also a selection.
    pub(super) fn open_link(&self, event: &NSEvent) -> bool {
        if self.ivars().editor || !event.modifierFlags().contains(NSEventModifierFlags::Command) {
            return false;
        }
        let Some(url) = self.session().and_then(|session| session.link_at(self.cell_at(event).0)) else {
            return false;
        };
        let Some(url) = NSURL::URLWithString(&NSString::from_str(&url)) else {
            return false;
        };
        NSWorkspace::sharedWorkspace().openURL(&url)
    }

    /// Sends the mouse to a program that asked for it (the IDE editor, Claude Code, vim…) as an SGR report.
    /// `Shift` keeps the mouse for PotterDeck, so text can still be selected. Returns whether it was sent.
    pub(super) fn report_mouse(&self, event: &NSEvent, button: u8, suffix: char) -> bool {
        if event.modifierFlags().contains(NSEventModifierFlags::Shift) {
            return false;
        }
        let Some(session) = self.session() else {
            return false;
        };
        let mode = *session.terminal.lock().mode();
        match potterdeck::wheel::report_policy(mode, button) {
            potterdeck::wheel::Report::Handle => return false,
            potterdeck::wheel::Report::Swallow => return true,
            potterdeck::wheel::Report::Send => {}
        }
        let state = self.ivars();
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        let size = state.size.get();
        let column =
            (((point.x - INSET) / state.cell_width.get()).max(0.0) as usize).min(usize::from(size.columns.max(1) - 1));
        let line =
            (((point.y - INSET) / state.cell_height.get()).max(0.0) as usize).min(usize::from(size.rows.max(1) - 1));
        let flags = event.modifierFlags();
        session.write(potterdeck::wheel::sgr_report(
            button,
            column,
            line,
            flags.contains(NSEventModifierFlags::Option),
            flags.contains(NSEventModifierFlags::Control),
            suffix == 'm',
        ));
        true
    }

    /// Sends the wheel to a full-screen program (vim, less, Claude Code…) when it asked for it.
    /// `Shift` keeps the wheel for PotterDeck's own history. Returns whether it was handled.
    pub(super) fn forward_wheel(&self, event: &NSEvent) -> bool {
        if event.modifierFlags().contains(NSEventModifierFlags::Shift) {
            return false;
        }
        let Some(session) = self.session() else { return false };
        let mode = *session.terminal.lock().mode();
        let state = self.ivars();
        if !potterdeck::wheel::wants_wheel(mode) {
            state.wheel.set(0.0);
            return false;
        }
        let mut delta = event.scrollingDeltaY();
        if event.hasPreciseScrollingDeltas() {
            delta /= state.cell_height.get();
        }
        // A trackpad sends many small events: one report per whole line crossed.
        let total = state.wheel.get() + delta;
        let whole = total.trunc().clamp(-20.0, 20.0);
        state.wheel.set(total - whole);
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        let size = state.size.get();
        let column = (((point.x - INSET) / state.cell_width.get()).max(0.0) as usize).min(usize::from(size.columns.max(1) - 1));
        let line = (((point.y - INSET) / state.cell_height.get()).max(0.0) as usize).min(usize::from(size.rows.max(1) - 1));
        let flags = event.modifierFlags();
        if let Some(bytes) = potterdeck::wheel::wheel_bytes(
            mode,
            whole as i32,
            column,
            line,
            flags.contains(NSEventModifierFlags::Option),
            flags.contains(NSEventModifierFlags::Control),
        ) {
            session.write(bytes);
        }
        true
    }

    /// Watches the mouse over the whole pane, also when it is not the one with focus.
    pub(super) fn install_tracking_area(&self) {
        for area in self.trackingAreas().iter() {
            self.removeTrackingArea(&area);
        }
        let options = NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::ActiveInKeyWindow
            | NSTrackingAreaOptions::InVisibleRect;
        let area: Retained<NSTrackingArea> = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                self.mtm().alloc(),
                self.bounds(),
                options,
                Some(self),
                None,
            )
        };
        self.addTrackingArea(&area);
    }

    /// Remembers the cell under the mouse (`None` once it leaves) and updates the hint.
    pub(super) fn track_hover(&self, event: Option<&NSEvent>) {
        let cell = event.map(|event| self.cell_at(event).0);
        self.ivars().hover.set(cell.map(|cell| (cell.line, cell.column.0)));
        self.refresh_link_hint();
    }

    /// The link `⌘` would open from the cell under the mouse: its id in `links`.
    pub(super) fn hot_link(&self, links: &Links) -> Option<usize> {
        if self.ivars().editor || !NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Command) {
            return None;
        }
        let (line, column) = self.ivars().hover.get()?;
        links.id_at(Point::new(line, Column(column)))
    }

    /// Underline and pointing hand follow the mouse and `⌘`.
    pub(super) fn refresh_link_hint(&self) {
        let hot = self.session().is_some_and(|session| self.hot_link(&session.viewport_links()).is_some());
        if hot != self.ivars().hand.replace(hot) {
            if hot { NSCursor::pointingHandCursor().set() } else { NSCursor::arrowCursor().set() }
        }
        self.setNeedsDisplay(true);
    }
}
