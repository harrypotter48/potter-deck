//! Capture the live tabs and splits as a `layout::Saved`, and rebuild them from one.
use std::path::{Path, PathBuf};

use objc2::{MainThreadMarker, MainThreadOnly};
use objc2::rc::Retained;
use objc2_app_kit::{NSSplitView, NSTabView, NSTabViewItem, NSView};
use objc2_foundation::NSRect;
use potterdeck::config;
use potterdeck::layout::{self, Node, Saved, Tab};

use super::{
    layout::{container, divider, half_frame, split_extent},
    panels::slot,
    running_tabs,
    tabs::{insert_tab, set_space, space_of},
};
use crate::terminal_view::TerminalView;

/// The window's tabs as they are now; `None` if there is no window yet.
pub(crate) fn capture() -> Option<Saved> {
    let tabs = running_tabs()?;
    capture_from(&tabs)
}

pub(crate) fn capture_from(tabs: &NSTabView) -> Option<Saved> {
    let selected = tabs.selectedTabViewItem();
    let mut saved = Vec::new();
    let mut selected_index = 0;
    for tab in tabs.tabViewItems().iter() {
        let Some(captured) = capture_tab(&tab) else { continue };
        if selected.as_ref().is_some_and(|current| std::ptr::eq(&**current, &*tab)) {
            selected_index = saved.len();
        }
        saved.push(captured);
    }
    (!saved.is_empty()).then_some(Saved { selected: selected_index, tabs: saved })
}

/// One tab with all its splits; `None` if it has no shell layout.
pub(crate) fn capture_tab(tab: &NSTabViewItem) -> Option<Tab> {
    // In IDE mode the shell layout is the first subview, hidden behind the editor.
    let root = tab.view(MainThreadMarker::new()?)?.subviews().firstObject()?;
    Some(Tab { label: super::alerts::plain_label(tab), space: space_of(tab), root: node(&root)? })
}

/// Adds `tab` as the last tab, selects it and records the workspace it belongs to.
pub(crate) fn insert(tabs: &NSTabView, tab: &Tab) {
    let mtm = tabs.mtm();
    let area = tabs.contentRect();
    let view = build(mtm, area, &tab.root);
    insert_tab(tabs, &tab.label, &container(mtm, area, &view));
    if let (Some(space), Some(item)) = (tab.space.as_deref(), tabs.selectedTabViewItem()) {
        set_space(&item, Some(space));
    }
}

pub(crate) fn node(view: &NSView) -> Option<Node> {
    if let Some(terminal) = view.downcast_ref::<TerminalView>() {
        return Some(Node::Pane(terminal.live_directory()));
    }
    if let Some(split) = view.downcast_ref::<NSSplitView>() {
        let children = split.arrangedSubviews();
        if children.count() == 2 {
            let first = children.objectAtIndex(0);
            let second = children.objectAtIndex(1);
            let usable = (split_extent(split) - split.dividerThickness()).max(1.0);
            let size = first.frame().size;
            let share = if split.isVertical() { size.width } else { size.height };
            let ratio = ((share / usable) * 1000.0).round().clamp(1.0, 999.0) as u16;
            return Some(Node::Split {
                vertical: split.isVertical(),
                ratio,
                first: Box::new(node(&first)?),
                second: Box::new(node(&second)?),
            });
        }
    }
    let subviews = view.subviews();
    (0..subviews.count()).find_map(|index| node(&subviews.objectAtIndex(index)))
}

/// After a layout change: saves once the views have settled, so a crash loses little.
pub(crate) fn save_soon() {
    dispatch2::DispatchQueue::main().exec_async(save_on_exit);
}

/// Keeps `layout.txt` in step with what is open (also called on exit).
pub(crate) fn save_on_exit() {
    if !config::current().restore_layout {
        return;
    }
    let Some(saved) = capture() else { return };
    if saved.is_worth_restoring() {
        if let Err(error) = layout::save(&saved) {
            eprintln!("PotterDeck: no pude guardar el layout: {error}");
        }
    } else if let Some(path) = layout::path() {
        // A plain launch must not bring back an older, richer layout.
        let _ = std::fs::remove_file(path);
    }
}

pub(crate) fn build(mtm: MainThreadMarker, frame: NSRect, node: &Node) -> Retained<NSView> {
    match node {
        Node::Pane(directory) => slot(mtm, frame, &usable(directory)),
        Node::Split { vertical, ratio, first, second } => {
            let split = divider(mtm, frame, *vertical);
            let half = half_frame(frame, *vertical);
            for child in [first, second] {
                let view = match &**child {
                    Node::Pane(_) => build(mtm, half, child),
                    Node::Split { .. } => container(mtm, half, &build(mtm, half, child)),
                };
                split.addArrangedSubview(&view);
            }
            split.adjustSubviews();
            let usable_extent = split_extent(&split) - split.dividerThickness();
            split.setPosition_ofDividerAtIndex(usable_extent * f64::from(*ratio) / 1000.0, 0);
            split.into_super()
        }
    }
}

/// A directory that was deleted or unmounted falls back to the home folder.
fn usable(directory: &Path) -> PathBuf {
    if directory.is_dir() {
        return directory.to_owned();
    }
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}
