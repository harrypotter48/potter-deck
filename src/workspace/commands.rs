//! Run layout commands that a shell asked for (`geminio`, `evanesco`, `portus`, `accio`).
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSTabView, NSTabViewItem};
use potterdeck::layout;
use potterdeck::term::{Command, Direction, Focus, Space, neighbor};

use super::{
    close_panel, cycle_focus, new_tab, running_tabs,
    panels::{split_toward, terminal_views},
};
use super::{
    snapshot::{capture_tab, insert},
    tabs::{set_space, space_of},
};
use crate::terminal_view::{TerminalView, find};

pub(crate) fn run(pane: u64, command: Command) -> Result<(), String> {
    let view = find(pane).ok_or("El panel que invocó el comando ya no está disponible.")?;
    if matches!(command, Command::NewTab) {
        new_tab(&view);
        return Ok(());
    }
    if let Command::Space(space) = command {
        let tabs = running_tabs().ok_or("La ventana de PotterDeck no está disponible.")?;
        return run_space(&tabs, pane, space);
    }
    if crate::ide::contains(pane) {
        return Err("Este panel está en el modo IDE: vuelve a los shells con ⌘⇧E.".into());
    }
    let tabs = running_tabs().ok_or("La ventana de PotterDeck no está disponible.")?;
    reveal(&tabs, pane)?;
    match command {
        Command::Split(direction) => {
            let vertical = matches!(direction, Direction::Right | Direction::Left);
            let before = matches!(direction, Direction::Left | Direction::Up);
            split_toward(&view, vertical, before);
        }
        Command::Close => close_panel(&view),
        Command::Focus(Focus::Next) => cycle_focus(&view, true),
        Command::Focus(Focus::Previous) => cycle_focus(&view, false),
        Command::Focus(Focus::Toward(direction)) => focus_toward(&tabs, &view, direction),
        Command::NewTab | Command::Space(_) => {}
    }
    Ok(())
}

/// Selects the tab holding `pane`, so selection-based actions act on it.
fn reveal(tabs: &NSTabView, pane: u64) -> Result<(), String> {
    let mtm = tabs.mtm();
    let tab: Retained<NSTabViewItem> = tabs
        .tabViewItems()
        .iter()
        .find(|tab| {
            tab.view(mtm)
                .is_some_and(|root| terminal_views(&root).iter().any(|view| view.id() == pane))
        })
        .ok_or("El panel que invocó el comando ya no está disponible.")?;
    if tabs.selectedTabViewItem().is_none_or(|selected| !std::ptr::eq(&*selected, &*tab)) {
        tabs.selectTabViewItem(Some(&tab));
    }
    Ok(())
}

fn focus_toward(tabs: &NSTabView, current: &TerminalView, direction: Direction) {
    let Some(root) = tabs
        .selectedTabViewItem()
        .and_then(|tab| tab.view(tabs.mtm()))
    else {
        return;
    };
    let panes = terminal_views(&root);
    let Some(from) = panes.iter().position(|view| std::ptr::eq(&**view, current)) else {
        return;
    };
    let frames: Vec<[f64; 4]> = panes
        .iter()
        .map(|pane| {
            let frame = pane.convertRect_toView(pane.bounds(), None);
            [frame.origin.x, frame.origin.y, frame.size.width, frame.size.height]
        })
        .collect();
    if let Some(next) = neighbor(&frames, from, direction) {
        panes[next].focus();
    }
}

fn tab_of(tabs: &NSTabView, pane: u64) -> Result<Retained<NSTabViewItem>, String> {
    let mtm = tabs.mtm();
    tabs.tabViewItems()
        .iter()
        .find(|tab| {
            tab.view(mtm)
                .is_some_and(|root| terminal_views(&root).iter().any(|view| view.id() == pane))
        })
        .ok_or_else(|| "El panel que invocó el comando ya no está disponible.".to_owned())
}

fn tab_with_space(tabs: &NSTabView, name: &str) -> Vec<Retained<NSTabViewItem>> {
    tabs.tabViewItems()
        .iter()
        .filter(|tab| space_of(tab).as_deref() == Some(name))
        .collect()
}

fn run_space(tabs: &NSTabView, pane: u64, space: Space) -> Result<(), String> {
    match space {
        Space::Save(name) => {
            let tab = tab_of(tabs, pane)?;
            let name = name
                .or_else(|| space_of(&tab))
                .ok_or("Esta pestaña no pertenece a ningún espacio: usa `pensieve save <nombre>`.")?;
            let captured = capture_tab(&tab).ok_or("La pestaña no tiene un layout que guardar.")?;
            layout::save_space(&name, &captured)?;
            // One tab per workspace: another tab that carried this name no longer does.
            for other in tab_with_space(tabs, &name) {
                set_space(&other, None);
            }
            set_space(&tab, Some(&name));
        }
        Space::Open(name) => {
            if let Some(tab) = tab_with_space(tabs, &name).first() {
                tabs.selectTabViewItem(Some(tab));
            } else {
                let mut saved = layout::load_space(&name)?;
                saved.label.clone_from(&name);
                insert(tabs, &saved);
            }
        }
        Space::Close(name) => {
            let name = match name {
                Some(name) => name,
                None => {
                    let tab = tab_of(tabs, pane)?;
                    space_of(&tab)
                }
                .ok_or("Esta pestaña no pertenece a ningún espacio: usa `pensieve close <nombre>`.")?,
            };
            let matches = tab_with_space(tabs, &name);
            if matches.is_empty() {
                return Err(format!("El espacio «{name}» no está abierto."));
            }
            if matches.len() as isize >= tabs.numberOfTabViewItems() {
                return Err("Cerrarlo dejaría la ventana sin pestañas: usa `evanesco` o ⌘Q.".into());
            }
            let mtm = tabs.mtm();
            for tab in matches {
                if let Some(root) = tab.view(mtm) {
                    for view in terminal_views(&root) {
                        if let Some(session) = view.session() {
                            session.close();
                        }
                    }
                }
                tabs.removeTabViewItem(&tab);
            }
        }
    }
    super::snapshot::save_soon();
    Ok(())
}
