//! Coordinate one Fresh process per IDE view and restore the original shell layout.
#[path = "ide/view.rs"]
mod view;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use dispatch2::DispatchQueue;
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::NSView;
use potterdeck::fresh::{self, Launch};
use potterdeck::term::OpenRequest;

use crate::terminal_view::TerminalView;
use crate::workspace::{fit, running_tabs, terminal_views};
use view::EditorView;

thread_local! {
    static MODES: RefCell<HashMap<u64, Mode>> = RefCell::new(HashMap::new());
    static NEXT_LAUNCH: Cell<u64> = const { Cell::new(0) };
}

struct Mode {
    launch_id: u64,
    origin: Retained<TerminalView>,
    root: Retained<NSView>,
    retained_layout: Retained<NSView>,
    view: Retained<EditorView>,
    editor: Option<Retained<TerminalView>>,
}

pub(crate) fn open(request: OpenRequest) -> Result<(), String> {
    let tabs = running_tabs().ok_or("La ventana de PotterDeck no está disponible.")?;
    let mtm = tabs.mtm();
    let (tab, root, origin) = tabs
        .tabViewItems()
        .iter()
        .find_map(|tab| {
            let root = tab.view(mtm)?;
            let pane = terminal_views(&root)
                .into_iter()
                .find(|pane| pane.id() == request.pane)?;
            Some((tab, root, pane))
        })
        .ok_or("El split que invocó el comando ya no está disponible.")?;

    if MODES.with(|modes| {
        modes
            .borrow()
            .values()
            .any(|mode| std::ptr::eq(&*mode.root, &*root))
    }) {
        return Err("Esta pestaña ya está en Fresh.".into());
    }
    let retained_layout = root
        .subviews()
        .firstObject()
        .ok_or("La pestaña no tiene un layout.")?;
    let launch_id = NEXT_LAUNCH.with(|next| next.replace(next.get() + 1));
    let pane = origin.id();
    let view = EditorView::new(mtm, pane, root.bounds());
    tabs.selectTabViewItem(Some(&tab));
    retained_layout.setHidden(true);
    fit(&root, &view);
    MODES.with(|modes| {
        modes.borrow_mut().insert(
            pane,
            Mode {
                launch_id,
                origin,
                root,
                retained_layout,
                view,
                editor: None,
            },
        )
    });
    if let Err(error) = std::thread::Builder::new()
        .name("Preparar Fresh".into())
        .spawn(move || {
            let result = fresh::prepare(request.target).map_err(|error| error.to_string());
            DispatchQueue::main().exec_async(move || ready(pane, launch_id, result));
        })
    {
        restore(pane);
        return Err(error.to_string());
    }
    Ok(())
}

fn ready(pane: u64, launch_id: u64, result: Result<Launch, String>) {
    let view = MODES.with(|modes| {
        modes
            .borrow()
            .get(&pane)
            .filter(|mode| mode.launch_id == launch_id)
            .map(|mode| mode.view.clone())
    });
    let Some(view) = view else { return };

    match result.and_then(|launch| {
        TerminalView::editor(
            view.mtm(),
            view.editor_frame(),
            &launch.directory,
            launch.shell,
        )
    }) {
        Ok(editor) => {
            MODES.with(|modes| {
                if let Some(mode) = modes.borrow_mut().get_mut(&pane) {
                    mode.editor = Some(editor.clone());
                }
            });
            view.show_editor(&editor);
            editor.focus();
        }
        Err(error) => view.show_error(&error),
    }
}

pub(crate) fn contains(pane: u64) -> bool {
    origin_for(pane).is_some()
}

fn origin_for(pane: u64) -> Option<u64> {
    MODES.with(|modes| {
        modes.borrow().iter().find_map(|(&origin, mode)| {
            (origin == pane
                || mode
                    .editor
                    .as_ref()
                    .is_some_and(|editor| editor.id() == pane))
            .then_some(origin)
        })
    })
}

pub(crate) fn request_return(pane: u64) -> bool {
    let Some(origin) = origin_for(pane) else {
        return false;
    };
    let editor = MODES.with(|modes| modes.borrow()[&origin].editor.clone());
    if let Some(editor) = editor
        && let Some(session) = editor.session().filter(|session| session.alive())
    {
        editor.focus();
        session.write(vec![17]); // Fresh handles Ctrl+Q and its save/discard prompt.
    } else {
        restore(origin);
    }
    true
}

pub(crate) fn editor_exited(pane: u64) {
    if let Some(origin) = origin_for(pane) {
        restore(origin);
    }
}

fn restore(origin: u64) {
    let mode = MODES.with(|modes| modes.borrow_mut().remove(&origin));
    let Some(mode) = mode else { return };
    mode.view.removeFromSuperview();
    mode.retained_layout.setHidden(false);
    mode.origin.focus();
}
