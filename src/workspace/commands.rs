//! Run layout commands that a shell asked for (`geminio`, `evanesco`, `portus`, `accio`).
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSTabView, NSTabViewItem};
use potterdeck::term::{Command, Direction, Focus, neighbor};

use super::{
    close_panel, cycle_focus, new_tab, running_tabs,
    panels::{split_toward, terminal_views},
};
use crate::terminal_view::{TerminalView, find};

pub(crate) fn run(pane: u64, command: Command) -> Result<(), String> {
    let view = find(pane).ok_or("El panel que invocó el comando ya no está disponible.")?;
    if matches!(command, Command::NewTab) {
        new_tab(&view);
        return Ok(());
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
        Command::NewTab => {}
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
