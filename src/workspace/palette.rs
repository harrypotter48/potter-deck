//! The command palette (⌘⇧P): a searchable list of actions, tabs and saved workspaces.
use std::cell::{Cell, RefCell};

use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::runtime::Sel;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSAutoresizingMaskOptions, NSBox, NSBoxType, NSColor, NSControl,
    NSControlTextEditingDelegate, NSEvent, NSFocusRingType, NSFont, NSTextField,
    NSTextFieldDelegate, NSTextView, NSTitlePosition, NSView,
};
use objc2_foundation::{NSNotification, NSObjectProtocol, NSSize, NSString};
use potterdeck::config::{self, Action};
use potterdeck::layout;
use potterdeck::palette;
use potterdeck::term::{Command, OpenRequest, OpenTarget, Space};

use super::tabs::space_of;
use super::{close_panel, commands, cycle_focus, rename_selected_tab, running_tabs, split};
use crate::terminal_view::{TerminalView, find, rect};

const WIDTH: f64 = 560.0;
const ROW: f64 = 26.0;
const FIELD: f64 = 30.0;
const PAD: f64 = 10.0;
const VISIBLE: usize = 10;
const TOP_MARGIN: f64 = 70.0;

#[derive(Clone)]
enum Act {
    NewTab,
    RenameTab,
    ClosePanel,
    SplitRight,
    SplitDown,
    NextPanel,
    PreviousPanel,
    ReturnFromIde,
    OpenConfig,
    Theme(Option<&'static str>),
    Update,
    GoTab(usize),
    Space(String),
}

struct Entry {
    title: String,
    hint: String,
    act: Act,
}

struct State {
    entries: Vec<Entry>,
    shown: Vec<usize>,
    selected: usize,
    offset: usize,
}

pub(super) struct Parts {
    pane: u64,
    state: RefCell<State>,
    boxed: Retained<NSBox>,
    field: Retained<NSTextField>,
    titles: Vec<Retained<NSTextField>>,
    hints: Vec<Retained<NSTextField>>,
    closed: Cell<bool>,
}

thread_local! {
    static OPEN: RefCell<Option<Weak<PaletteView>>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Parts]
    pub(super) struct PaletteView;

    unsafe impl NSObjectProtocol for PaletteView {}

    unsafe impl NSControlTextEditingDelegate for PaletteView {
        #[unsafe(method(controlTextDidChange:))]
        fn controlTextDidChange(&self, _notification: &NSNotification) {
            self.refilter();
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn control_textView_doCommandBySelector(
            &self,
            _control: &NSControl,
            _text: &NSTextView,
            command: Sel,
        ) -> bool {
            self.handle(command)
        }
    }

    unsafe impl NSTextFieldDelegate for PaletteView {}

    impl PaletteView {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let parts = self.ivars();
            let inside = self.convertPoint_fromView(event.locationInWindow(), None);
            let frame = parts.boxed.frame();
            let in_box = inside.x >= frame.origin.x
                && inside.x < frame.origin.x + frame.size.width
                && inside.y >= frame.origin.y
                && inside.y < frame.origin.y + frame.size.height;
            if !in_box {
                self.close();
                return;
            }
            let Some(content) = parts.boxed.contentView() else { return };
            let point = content.convertPoint_fromView(event.locationInWindow(), None);
            let count = self.visible_rows();
            let row = (0..count).find(|&row| {
                let f = parts.titles[row].frame();
                point.y >= f.origin.y && point.y < f.origin.y + ROW
            });
            if let Some(row) = row {
                let index = parts.state.borrow().offset + row;
                if index < parts.state.borrow().shown.len() {
                    parts.state.borrow_mut().selected = index;
                    self.accept();
                }
            }
        }
    }
);

impl PaletteView {
    fn new(mtm: MainThreadMarker, bounds: objc2_foundation::NSRect, pane: u64, entries: Vec<Entry>) -> Retained<Self> {
        let theme = config::current();
        let color = |rgb: alacritty_terminal::vte::ansi::Rgb, alpha: f64| {
            NSColor::colorWithSRGBRed_green_blue_alpha(
                f64::from(rgb.r) / 255.0,
                f64::from(rgb.g) / 255.0,
                f64::from(rgb.b) / 255.0,
                alpha,
            )
        };
        let boxed = NSBox::new(mtm);
        boxed.setBoxType(NSBoxType::Custom);
        boxed.setTitlePosition(NSTitlePosition::NoTitle);
        boxed.setContentViewMargins(NSSize::new(0.0, 0.0));
        boxed.setCornerRadius(10.0);
        boxed.setBorderWidth(1.0);
        boxed.setBorderColor(&color(theme.border_color, 1.0));
        boxed.setFillColor(&color(theme.background, 1.0));

        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), rect(0.0, 0.0, WIDTH - 2.0 * PAD, FIELD));
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setFocusRingType(NSFocusRingType::None);
        field.setFont(Some(&NSFont::systemFontOfSize(17.0)));
        field.setTextColor(Some(&color(theme.foreground, 1.0)));
        field.setPlaceholderString(Some(&NSString::from_str("Lanza un hechizo, busca una pestaña o un recuerdo…")));

        let label = |align_right: bool, alpha: f64| {
            let label = NSTextField::labelWithString(&NSString::from_str(""), mtm);
            label.setFont(Some(&NSFont::systemFontOfSize(13.0)));
            label.setTextColor(Some(&color(theme.foreground, alpha)));
            if align_right {
                label.setAlignment(objc2_app_kit::NSTextAlignment::Right);
            }
            label
        };
        let titles: Vec<_> = (0..VISIBLE).map(|_| label(false, 1.0)).collect();
        let hints: Vec<_> = (0..VISIBLE).map(|_| label(true, 0.55)).collect();
        if let Some(content) = boxed.contentView() {
            content.addSubview(&field);
            for row in titles.iter().chain(&hints) {
                content.addSubview(row); // hints last, so they draw over the selection bar
            }
        }
        let shown = (0..entries.len()).collect();
        let this = Self::alloc(mtm).set_ivars(Parts {
            pane,
            state: RefCell::new(State { entries, shown, selected: 0, offset: 0 }),
            boxed,
            field,
            titles,
            hints,
            closed: Cell::new(false),
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: bounds] };
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        view.addSubview(&view.ivars().boxed);
        unsafe { view.ivars().field.setDelegate(Some(ProtocolObject::from_ref(&*view))) };
        view.render();
        view
    }

    fn visible_rows(&self) -> usize {
        let state = self.ivars().state.borrow();
        state.shown.len().saturating_sub(state.offset).min(VISIBLE)
    }

    fn refilter(&self) {
        let parts = self.ivars();
        let query = parts.field.stringValue().to_string();
        let mut state = parts.state.borrow_mut();
        let titles: Vec<&str> = state.entries.iter().map(|entry| entry.title.as_str()).collect();
        state.shown = palette::filter(&titles, &query);
        state.selected = 0;
        state.offset = 0;
        drop(state);
        self.render();
    }

    /// Lays out the box and fills its rows from the current state.
    fn render(&self) {
        let parts = self.ivars();
        let theme = config::current();
        let state = parts.state.borrow();
        let rows = state.shown.len().saturating_sub(state.offset).min(VISIBLE);
        let slots = rows.max(1);
        let height = FIELD + 3.0 * PAD + slots as f64 * ROW;
        let bounds = self.bounds();
        let x = ((bounds.size.width - WIDTH) / 2.0).max(0.0);
        let y = (bounds.size.height - TOP_MARGIN - height).max(0.0);
        parts.boxed.setFrame(rect(x, y, WIDTH, height));
        parts.field.setFrame(rect(PAD, height - PAD - FIELD, WIDTH - 2.0 * PAD, FIELD));
        let select = NSColor::colorWithSRGBRed_green_blue_alpha(
            f64::from(theme.selection.r) / 255.0,
            f64::from(theme.selection.g) / 255.0,
            f64::from(theme.selection.b) / 255.0,
            1.0,
        );
        for slot in 0..VISIBLE {
            let top = height - 2.0 * PAD - FIELD - (slot as f64 + 1.0) * ROW;
            let (title, hint, active) = if slot < rows {
                let index = state.offset + slot;
                let entry = &state.entries[state.shown[index]];
                (entry.title.as_str(), entry.hint.as_str(), index == state.selected)
            } else if slot == 0 {
                ("Sin resultados", "", false)
            } else {
                ("", "", false)
            };
            let visible = slot < slots;
            let label = &parts.titles[slot];
            label.setStringValue(&NSString::from_str(title));
            label.setFrame(rect(PAD, top + 3.0, WIDTH - 2.0 * PAD, ROW - 6.0));
            label.setHidden(!visible);
            label.setDrawsBackground(active);
            label.setBackgroundColor(Some(&select));
            let hint_label = &parts.hints[slot];
            hint_label.setStringValue(&NSString::from_str(hint));
            hint_label.setFrame(rect(WIDTH - PAD - 130.0, top + 3.0, 120.0, ROW - 6.0));
            hint_label.setHidden(!visible);
        }
    }

    fn handle(&self, command: Sel) -> bool {
        let parts = self.ivars();
        if command == sel!(moveUp:) {
            self.step(-1);
        } else if command == sel!(moveDown:) {
            self.step(1);
        } else if command == sel!(insertNewline:) {
            self.accept();
        } else if command == sel!(cancelOperation:) {
            self.close();
        } else {
            return false;
        }
        let _ = parts;
        true
    }

    fn step(&self, delta: isize) {
        {
            let mut state = self.ivars().state.borrow_mut();
            let last = state.shown.len().saturating_sub(1);
            state.selected = state.selected.saturating_add_signed(delta).min(last);
            if state.selected < state.offset {
                state.offset = state.selected;
            } else if state.selected >= state.offset + VISIBLE {
                state.offset = state.selected + 1 - VISIBLE;
            }
        }
        self.render();
    }

    fn accept(&self) {
        let (act, pane) = {
            let state = self.ivars().state.borrow();
            let Some(&index) = state.shown.get(state.selected) else { return };
            (state.entries[index].act.clone(), self.ivars().pane)
        };
        self.close();
        if let Err(error) = execute(act, pane) {
            eprintln!("Paleta: {error}");
        }
    }

    fn close(&self) {
        if self.ivars().closed.replace(true) {
            return;
        }
        OPEN.with(|open| *open.borrow_mut() = None);
        self.removeFromSuperview();
        if let Some(origin) = find(self.ivars().pane) {
            origin.focus();
        }
    }
}

/// Opens the palette over the key window, or closes it when it is already open.
pub(super) fn toggle(mtm: MainThreadMarker) {
    if let Some(open) = OPEN.with(|open| open.borrow().as_ref().and_then(Weak::load)) {
        open.close();
        return;
    }
    let app = NSApplication::sharedApplication(mtm);
    let Some(window) = app.keyWindow().or_else(|| app.mainWindow()).or_else(|| app.windows().firstObject()) else {
        return;
    };
    let Some(content) = window.contentView() else { return };
    let Some(tabs) = running_tabs() else { return };
    let Some(origin) = origin_pane(&window, &tabs) else { return };
    let entries = entries(&origin, &tabs);
    let view = PaletteView::new(mtm, content.bounds(), origin.id(), entries);
    content.addSubview(&view);
    OPEN.with(|open| *open.borrow_mut() = Some(Weak::new(&*view)));
    window.makeFirstResponder(Some(&view.ivars().field));
}

/// The panel the user was in: the focused one, or the first of the selected tab.
fn origin_pane(window: &objc2_app_kit::NSWindow, tabs: &objc2_app_kit::NSTabView) -> Option<Retained<TerminalView>> {
    if let Some(focused) = window.firstResponder().and_then(|responder| responder.downcast::<TerminalView>().ok()) {
        return Some(focused);
    }
    let root = tabs.selectedTabViewItem()?.view(tabs.mtm())?;
    super::terminal_views(&root).into_iter().next()
}

fn entries(origin: &TerminalView, tabs: &objc2_app_kit::NSTabView) -> Vec<Entry> {
    let config = config::current();
    let ide = crate::ide::contains(origin.id());
    let action = |title: &str, act: Act, key: Option<Action>| Entry {
        title: title.to_owned(),
        hint: key.map_or_else(String::new, |key| config.shortcut(key).symbols()),
        act,
    };
    let mut list = vec![action("Portus · Nueva pestaña", Act::NewTab, Some(Action::NewTab))];
    if ide {
        list.push(action("Finite · Volver a los splits", Act::ReturnFromIde, Some(Action::ReturnFromIde)));
    } else {
        list.extend([
            action("Transfiguración · Renombrar pestaña", Act::RenameTab, Some(Action::RenameTab)),
            action("Evanesco · Cerrar panel", Act::ClosePanel, Some(Action::ClosePanel)),
            action("Geminio · Dividir a la derecha", Act::SplitRight, Some(Action::SplitRight)),
            action("Geminio · Dividir hacia abajo", Act::SplitDown, Some(Action::SplitDown)),
            action("Accio · Ir al siguiente panel", Act::NextPanel, Some(Action::NextPanel)),
            action("Accio · Ir al panel anterior", Act::PreviousPanel, Some(Action::PreviousPanel)),
            action("Reparo · Abrir configuración", Act::OpenConfig, None),
        ]);
    }
    for theme in &config::THEMES {
        list.push(Entry {
            title: format!("Aspecto · Tema {}", theme.title),
            hint: if config.theme.as_deref() == Some(theme.name) { "activo".to_owned() } else { String::new() },
            act: Act::Theme(Some(theme.name)),
        });
    }
    if config.theme.is_some() {
        list.push(action("Aspecto · Quitar el tema (volver a mis colores)", Act::Theme(None), None));
    }
    if config.update_mode != potterdeck::update::Mode::Off {
        let newer = potterdeck::update::load_state().available.filter(|latest| {
            potterdeck::update::parse_version(latest) > potterdeck::update::parse_version(potterdeck::term::VERSION)
        });
        if let Some(latest) = newer {
            list.push(action(&format!("Episkey · Actualizar PotterDeck a {latest}"), Act::Update, None));
        }
    }
    let items = tabs.tabViewItems();
    let count = items.len();
    for (index, tab) in items.iter().enumerate() {
        let number = if index < 8 { Some(index + 1) } else if index + 1 == count { Some(9) } else { None };
        list.push(Entry {
            title: format!("Aparecer en: {}", super::alerts::plain_label(&tab)),
            hint: number.map_or_else(String::new, |n| format!("⌘{n}")),
            act: Act::GoTab(index),
        });
    }
    for name in layout::list_spaces() {
        let open = items.iter().any(|tab| space_of(&tab).as_deref() == Some(name.as_str()));
        let verb = if open { "Pensieve · Ir a" } else { "Pensieve · Abrir" };
        list.push(Entry { title: format!("{verb}: {name}"), hint: String::new(), act: Act::Space(name) });
    }
    list
}

fn execute(act: Act, pane: u64) -> Result<(), String> {
    match act {
        Act::NewTab => commands::run(pane, Command::NewTab),
        Act::Space(name) => commands::run(pane, Command::Space(Space::Open(name))),
        Act::ReturnFromIde => {
            crate::ide::request_return(pane);
            Ok(())
        }
        Act::OpenConfig => {
            let path = config::ensure_default_file().map_err(|error| error.to_string())?;
            let path = path.canonicalize().map_err(|error| error.to_string())?;
            crate::ide::open(OpenRequest { pane, target: OpenTarget::File { path, line: None } })
        }
        Act::Theme(name) => config::save_theme(name).map_err(|error| error.to_string()),
        Act::Update => {
            // Descarga y verifica en segundo plano; el resultado llega como notificación.
            std::thread::spawn(|| {
                let result = potterdeck::update::installed_app().and_then(|app| {
                    potterdeck::update::install(&potterdeck::update::Source::official(), potterdeck::term::VERSION, &app)
                });
                let message = match result {
                    Ok(potterdeck::update::Check::Newer(version)) => format!("Actualizado a {version}. Reinicia PotterDeck para usarla."),
                    Ok(potterdeck::update::Check::UpToDate) => "PotterDeck ya está al día.".to_owned(),
                    Err(error) => format!("No se pudo actualizar: {error}"),
                };
                dispatch2::DispatchQueue::main().exec_async(move || crate::workspace::announce(&message));
            });
            Ok(())
        }
        Act::GoTab(index) => {
            let tabs = running_tabs().ok_or("La ventana de PotterDeck no está disponible.")?;
            tabs.selectTabViewItemAtIndex(isize::try_from(index).unwrap_or(0));
            Ok(())
        }
        Act::RenameTab | Act::ClosePanel | Act::SplitRight | Act::SplitDown | Act::NextPanel | Act::PreviousPanel => {
            let view = find(pane).ok_or("El panel de origen ya no está disponible.")?;
            match act {
                Act::RenameTab => rename_selected_tab(&view),
                Act::ClosePanel => close_panel(&view),
                Act::SplitRight => split(&view, true),
                Act::SplitDown => split(&view, false),
                Act::NextPanel => cycle_focus(&view, true),
                _ => cycle_focus(&view, false),
            }
            Ok(())
        }
    }
}

/// `⌘1` to `⌘8` select that tab; `⌘9` selects the last one. Missing tabs do nothing.
pub(super) fn select_number(number: isize) {
    let Some(tabs) = running_tabs() else { return };
    let count = tabs.numberOfTabViewItems();
    let index = if number >= 9 { count - 1 } else { number - 1 };
    if (0..count).contains(&index) {
        tabs.selectTabViewItemAtIndex(index);
    }
}

/// Drives the palette without key events, for the native test.
#[cfg(feature = "native-tests")]
#[allow(dead_code)] // only the native test calls these
pub(crate) mod testing {
    use super::*;

    fn open() -> Option<Retained<PaletteView>> {
        OPEN.with(|open| open.borrow().as_ref().and_then(Weak::load))
    }

    pub(crate) fn is_open() -> bool {
        open().is_some()
    }

    pub(crate) fn toggle(mtm: MainThreadMarker) {
        super::toggle(mtm);
    }

    pub(crate) fn search(text: &str) {
        let view = open().expect("palette open");
        view.ivars().field.setStringValue(&NSString::from_str(text));
        view.refilter();
    }

    pub(crate) fn titles() -> Vec<String> {
        let view = open().expect("palette open");
        let state = view.ivars().state.borrow();
        state.shown.iter().map(|&index| state.entries[index].title.clone()).collect()
    }

    pub(crate) fn hint_of(title: &str) -> Option<String> {
        let view = open()?;
        let state = view.ivars().state.borrow();
        state.entries.iter().find(|entry| entry.title == title).map(|entry| entry.hint.clone())
    }

    pub(crate) fn press(command: Sel) -> bool {
        open().expect("palette open").handle(command)
    }

    pub(crate) fn select_number(number: isize) {
        super::select_number(number);
    }
}
