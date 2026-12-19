//! La ventana real para la Varita (spec 017): lee las pestañas y paneles vivos desde el hilo principal.
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSTabViewItem, NSView};
use potterdeck::term::Command;
use potterdeck::wand::{PaneInfo, TabInfo, Window};

use super::{alerts::plain_label, running_tabs, tabs::space_of};
use crate::terminal_view::TerminalView;

pub(crate) struct AppWindow;

/// Todos los paneles de una vista, también los que el modo IDE tiene ocultos.
fn all_panes(view: &NSView, into: &mut Vec<Retained<TerminalView>>) {
    let subviews = view.subviews();
    for index in 0..subviews.count() {
        let child = subviews.objectAtIndex(index);
        match child.downcast::<TerminalView>() {
            Ok(terminal) => into.push(terminal),
            Err(container) => all_panes(&container, into),
        }
    }
}

fn panes_of(tab: &NSTabViewItem) -> Vec<Retained<TerminalView>> {
    let mut found = Vec::new();
    if let Some(root) = MainThreadMarker::new().and_then(|mtm| tab.view(mtm)) {
        all_panes(&root, &mut found);
    }
    found
}

impl Window for AppWindow {
    fn tabs(&self) -> Vec<TabInfo> {
        let Some(tabs) = running_tabs() else { return Vec::new() };
        let selected = tabs.selectedTabViewItem();
        tabs.tabViewItems()
            .iter()
            .enumerate()
            .map(|(index, tab)| TabInfo {
                id: index as u64 + 1,
                title: plain_label(&tab),
                space: space_of(&tab),
                selected: selected.as_ref().is_some_and(|current| std::ptr::eq(&**current, &*tab)),
                panes: panes_of(&tab).iter().map(|pane| pane.id()).collect(),
            })
            .collect()
    }

    fn panes(&self) -> Vec<PaneInfo> {
        let Some(tabs) = running_tabs() else { return Vec::new() };
        let responder = tabs.window().and_then(|window| window.firstResponder());
        let mut list = Vec::new();
        for (index, tab) in tabs.tabViewItems().iter().enumerate() {
            for pane in panes_of(&tab) {
                let session = pane.session();
                let size = session.map(|session| session.size());
                list.push(PaneInfo {
                    id: pane.id(),
                    tab: index as u64 + 1,
                    cwd: pane.live_directory().display().to_string(),
                    alive: session.is_some_and(|session| session.alive()),
                    focused: responder.as_ref().is_some_and(|focused| std::ptr::eq(&**focused as *const _ as *const u8, &*pane as *const _ as *const u8)),
                    cols: size.map_or(0, |size| size.columns),
                    rows: size.map_or(0, |size| size.rows),
                    ide: crate::ide::contains(pane.id()),
                    running: session.and_then(|session| session.commands.running()),
                    last_exit: session.and_then(|session| session.commands.last()).and_then(|done| done.code),
                });
            }
        }
        list
    }

    fn act(&self, pane: u64, command: Command) -> Result<(), String> {
        super::commands::run(pane, command)
    }
}
