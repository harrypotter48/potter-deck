use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::tty;
use dispatch2::DispatchQueue;
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSEvent, NSFont, NSFontWeightRegular, NSPasteboard, NSPasteboardTypeString, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use potterdeck::config;
use potterdeck::session::{Session, Size, login_shell};

use potterdeck::kitty::{self, Encoded, Phase};
#[path = "terminal_view/keyboard.rs"]
mod keyboard;
#[path = "terminal_view/pointer.rs"]
mod pointer;
#[path = "terminal_view/render.rs"]
mod render;

const INSET: f64 = 9.0;
static NEXT_VIEW: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static VIEWS: RefCell<HashMap<u64, Weak<TerminalView>>> = RefCell::new(HashMap::new());
}

pub(crate) struct PaneState {
    id: u64,
    editor: bool,
    session: Result<Session, String>,
    directory: PathBuf,
    font: RefCell<Retained<NSFont>>,
    cell_width: Cell<f64>,
    cell_height: Cell<f64>,
    size: Cell<Size>,
    /// The cell under the mouse, to underline the link there while `⌘` is held.
    hover: Cell<Option<(usize, usize)>>,
    hand: Cell<bool>,
    /// Wheel movement not yet worth a whole line, kept between trackpad events.
    wheel: Cell<f64>,
}

impl Drop for PaneState {
    fn drop(&mut self) {
        let _ = VIEWS.try_with(|views| views.borrow_mut().remove(&self.id));
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = PaneState]
    pub(crate) struct TerminalView;

    impl TerminalView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool { true }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool { true }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            self.set_focused(true);
            true
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            self.set_focused(false);
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.sync_size();
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> bool {
            config::current().window_opacity >= 1.0
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw_contents();
        }

        #[unsafe(method(keyUp:))]
        fn key_up(&self, event: &NSEvent) {
            self.send_kitty(event, Phase::Release);
        }

        #[unsafe(method(flagsChanged:))]
        fn flags_changed(&self, event: &NSEvent) {
            self.refresh_link_hint();
            if let Some(phase) = keyboard::modifier_phase(event) {
                self.send_kitty(event, phase);
            }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let Some(session) = self.session() else { return };
            session.reset_keyboard_if_shell_foreground();
            let mode = *session.terminal.lock().mode();
            let phase = if event.isARepeat() { Phase::Repeat } else { Phase::Press };
            if kitty::active(mode) {
                match keyboard::kitty_bytes(event, phase, mode) {
                    Encoded::Send(bytes) => {
                        session.write(bytes);
                        return;
                    }
                    Encoded::Nothing => return,
                    Encoded::Classic => {}
                }
            }
            if let Some(bytes) = keyboard::key_bytes(event, mode) {
                {
                    let mut term = session.terminal.lock();
                    term.selection = None;
                    term.scroll_display(alacritty_terminal::grid::Scroll::Bottom);
                }
                session.write(bytes);
                self.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.focus();
            if self.open_link(event) { return; }
            if self.report_mouse(event, 0, 'M') { return; }
            let kind = match event.clickCount() {
                1 => SelectionType::Simple,
                2 => SelectionType::Semantic,
                _ => SelectionType::Lines,
            };
            self.select(event, Some(kind));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if self.report_mouse(event, 32, 'M') { return; }
            self.select(event, None);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            self.track_hover(Some(event));
            // Only programs that asked for every movement get it.
            self.report_mouse(event, 35, 'M');
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.focus();
            self.report_mouse(event, 2, 'M');
        }

        #[unsafe(method(rightMouseDragged:))]
        fn right_mouse_dragged(&self, event: &NSEvent) {
            self.report_mouse(event, 34, 'M');
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.report_mouse(event, 2, 'm');
        }

        #[unsafe(method(otherMouseDown:))]
        fn other_mouse_down(&self, event: &NSEvent) {
            self.focus();
            self.report_mouse(event, 1, 'M');
        }

        #[unsafe(method(otherMouseDragged:))]
        fn other_mouse_dragged(&self, event: &NSEvent) {
            self.report_mouse(event, 33, 'M');
        }

        #[unsafe(method(otherMouseUp:))]
        fn other_mouse_up(&self, event: &NSEvent) {
            self.report_mouse(event, 1, 'm');
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.track_hover(None);
        }

        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking_areas(&self) {
            let _: () = unsafe { msg_send![super(self), updateTrackingAreas] };
            self.install_tracking_area();
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.report_mouse(event, 0, 'm');
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            if self.forward_wheel(event) {
                return;
            }
            let mut delta = event.scrollingDeltaY();
            if event.hasPreciseScrollingDeltas() {
                delta /= self.ivars().cell_height.get();
            }
            if delta != 0.0 {
                self.scroll_lines(delta.signum() as i32 * delta.abs().ceil().min(20.0) as i32);
            }
        }

        #[unsafe(method(copy:))]
        fn copy(&self, _sender: Option<&AnyObject>) {
            if !self.copy_to(&NSPasteboard::generalPasteboard()) && self.ivars().editor
                && let Some(session) = self.session()
            {
                session.write(vec![3]);
            }
        }

        #[unsafe(method(paste:))]
        fn paste(&self, _sender: Option<&AnyObject>) {
            self.paste_from(&NSPasteboard::generalPasteboard());
        }

        #[unsafe(method(potterSplitRight:))]
        fn split_right(&self, _sender: Option<&AnyObject>) {
            crate::workspace::split(self, true);
        }

        #[unsafe(method(potterSplitDown:))]
        fn split_down(&self, _sender: Option<&AnyObject>) {
            crate::workspace::split(self, false);
        }

        #[unsafe(method(potterNextPanel:))]
        fn next_panel(&self, _sender: Option<&AnyObject>) {
            crate::workspace::cycle_focus(self, true);
        }

        #[unsafe(method(potterPreviousPanel:))]
        fn previous_panel(&self, _sender: Option<&AnyObject>) {
            crate::workspace::cycle_focus(self, false);
        }

        #[unsafe(method(potterNewTab:))]
        fn new_tab(&self, _sender: Option<&AnyObject>) {
            crate::workspace::new_tab(self);
        }

        #[unsafe(method(potterClosePanel:))]
        fn close_panel(&self, _sender: Option<&AnyObject>) {
            crate::workspace::close_panel(self);
        }

        #[unsafe(method(potterReturnFromIde:))]
        fn return_from_ide(&self, _sender: Option<&AnyObject>) {
            crate::ide::request_return(self.id());
        }

        #[unsafe(method(potterRenameTab:))]
        fn rename_tab(&self, _sender: Option<&AnyObject>) {
            crate::workspace::rename_selected_tab(self);
        }
    }
);

impl TerminalView {
    pub(crate) fn new(mtm: MainThreadMarker, frame: NSRect, directory: &Path) -> Retained<Self> {
        Self::with_program(mtm, frame, directory, None)
    }

    pub(crate) fn editor(
        mtm: MainThreadMarker,
        frame: NSRect,
        directory: &Path,
        program: tty::Shell,
    ) -> Result<Retained<Self>, String> {
        let view = Self::with_program(mtm, frame, directory, Some(program));
        if let Err(error) = &view.ivars().session {
            return Err(error.clone());
        }
        Ok(view)
    }

    fn with_program(
        mtm: MainThreadMarker,
        frame: NSRect,
        directory: &Path,
        program: Option<tty::Shell>,
    ) -> Retained<Self> {
        let id = NEXT_VIEW.fetch_add(1, Ordering::Relaxed);
        let editor = program.is_some();
        let (font, cell_width, cell_height) = font_metrics(&config::current());
        let size = terminal_size(frame.size, cell_width, cell_height);
        let queued = Arc::new(AtomicBool::new(false));
        let env = if editor {
            Ok(HashMap::new())
        } else {
            crate::workspace::shell_env(id)
        };
        let session = env
            .and_then(|env| {
                Session::spawn_program(
                    directory,
                    size,
                    program.unwrap_or_else(login_shell),
                    env,
                    move || {
                        if queued.swap(true, Ordering::AcqRel) {
                            return;
                        }
                        let queued = Arc::clone(&queued);
                        DispatchQueue::main().exec_async(move || {
                            queued.store(false, Ordering::Release);
                            let view =
                                VIEWS.with(|views| views.borrow().get(&id).and_then(Weak::load));
                            if let Some(view) = view {
                                view.setNeedsDisplay(true);
                                if view.ivars().editor
                                    && view.session().is_some_and(|session| !session.alive())
                                {
                                    crate::ide::editor_exited(id);
                                }
                            }
                        });
                    },
                )
            })
            .map_err(|error| format!("{}: {error}", if editor { "Fresh" } else { "zsh" }));
        let view = Self::alloc(mtm).set_ivars(PaneState {
            id,
            editor,
            session,
            directory: directory.to_owned(),
            font: RefCell::new(font),
            cell_width: Cell::new(cell_width),
            cell_height: Cell::new(cell_height),
            size: Cell::new(size),
            hover: Cell::new(None),
            hand: Cell::new(false),
            wheel: Cell::new(0.0),
        });
        let view: Retained<Self> = unsafe { msg_send![super(view), initWithFrame: frame] };
        if let Some(session) = view.session() {
            session.commands.on_finish(move |finished| {
                DispatchQueue::main().exec_async(move || crate::workspace::alerts::command_finished(id, &finished));
            });
        }
        VIEWS.with(|views| views.borrow_mut().insert(id, Weak::new(&*view)));
        view
    }

    pub(crate) fn id(&self) -> u64 {
        self.ivars().id
    }

    pub(crate) fn session(&self) -> Option<&Session> {
        self.ivars().session.as_ref().ok()
    }

    /// Where this shell is now; new panels and tabs start there.
    pub(crate) fn live_directory(&self) -> PathBuf {
        self.session()
            .map_or_else(|| self.ivars().directory.clone(), Session::current_directory)
    }

    pub(crate) fn focus(&self) {
        if let Some(window) = self.window() {
            window.makeFirstResponder(Some(self));
            crate::workspace::refresh_focus(&window);
        }
    }

    fn has_keyboard_focus(&self) -> bool {
        let this: &objc2_app_kit::NSResponder = self;
        self.window()
            .and_then(|window| window.firstResponder())
            .is_some_and(|responder| std::ptr::eq(&*responder, this))
    }

    pub(crate) fn copy_to(&self, pasteboard: &NSPasteboard) -> bool {
        let Some(text) = self.session().and_then(Session::selection) else {
            return false;
        };
        pasteboard.clearContents();
        pasteboard.setString_forType(&NSString::from_str(&text), unsafe {
            NSPasteboardTypeString
        })
    }

    pub(crate) fn paste_from(&self, pasteboard: &NSPasteboard) -> bool {
        let Some(session) = self.session().filter(|session| session.alive()) else {
            return false;
        };
        let Some(text) = pasteboard.stringForType(unsafe { NSPasteboardTypeString }) else {
            return false;
        };
        session.paste(&text.to_string())
    }

    pub(crate) fn set_focused(&self, focused: bool) {
        if let Some(session) = self.session() {
            session.focus(focused);
        }
        self.setNeedsDisplay(true);
    }

    /// Re-reads font and history from the live configuration without touching the process.
    pub(crate) fn reload_style(&self) {
        let config = config::current();
        let (font, cell_width, cell_height) = font_metrics(&config);
        let state = self.ivars();
        *state.font.borrow_mut() = font;
        state.cell_width.set(cell_width);
        state.cell_height.set(cell_height);
        if let Some(session) = self.session() {
            session.set_scrollback(config.scrollback);
        }
        self.sync_size();
        self.setNeedsDisplay(true);
    }

    /// Moves through the history and repaints: without the redraw the view only moves when new output arrives.
    pub(crate) fn scroll_lines(&self, lines: i32) {
        if let Some(session) = self.session() {
            session.scroll(lines);
            self.setNeedsDisplay(true);
        }
    }

    /// Key releases and modifier changes only reach programs that asked for event types.
    fn send_kitty(&self, event: &NSEvent, phase: Phase) {
        let Some(session) = self.session() else { return };
        let mode = *session.terminal.lock().mode();
        if kitty::active(mode)
            && let Encoded::Send(bytes) = keyboard::kitty_bytes(event, phase, mode)
        {
            session.write(bytes);
        }
    }

    fn sync_size(&self) {
        let state = self.ivars();
        let size = terminal_size(
            self.bounds().size,
            state.cell_width.get(),
            state.cell_height.get(),
        );
        if size != state.size.replace(size) {
            if let Some(session) = self.session() {
                session.resize(size);
            }
            self.setNeedsDisplay(true);
        }
    }
}

/// Applies the live configuration to every terminal view, including hidden ones.
pub(crate) fn find(id: u64) -> Option<Retained<TerminalView>> {
    VIEWS.with(|views| views.borrow().get(&id).and_then(Weak::load))
}

pub(crate) fn reload_all() {
    let views: Vec<_> = VIEWS.with(|views| views.borrow().values().filter_map(Weak::load).collect());
    for view in views {
        view.reload_style();
    }
}

fn font_metrics(config: &config::Config) -> (Retained<NSFont>, f64, f64) {
    let font = config
        .font_family
        .as_deref()
        .and_then(|family| NSFont::fontWithName_size(&NSString::from_str(family), config.font_size))
        .unwrap_or_else(|| {
            NSFont::monospacedSystemFontOfSize_weight(config.font_size, unsafe {
                NSFontWeightRegular
            })
        });
    let cell_width = font.maximumAdvancement().width.ceil().max(1.0);
    let cell_height = (font.ascender() - font.descender() + font.leading() + 3.0).ceil();
    (font, cell_width, cell_height)
}

pub(crate) fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

fn terminal_size(size: NSSize, cell_width: f64, cell_height: f64) -> Size {
    Size {
        columns: (((size.width - 2.0 * INSET) / cell_width) as u16).max(2),
        rows: (((size.height - 2.0 * INSET) / cell_height) as u16).max(1),
        cell_width: cell_width as u16,
        cell_height: cell_height as u16,
    }
}
