//! Change terminal pane layout, focus and lifetimes.
use super::{
    layout::{divider, equalize, fit, half_frame},
    tabs_for,
};
use crate::terminal_view::TerminalView;
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{NSSplitView, NSTabView, NSView, NSWindow};
use objc2_foundation::NSRect;
use std::path::Path;

pub(crate) fn split(current: &TerminalView, vertical: bool) {
    split_toward(current, vertical, false);
}

/// Splits `current`; `before` puts the new panel left of / above it.
pub(crate) fn split_toward(current: &TerminalView, vertical: bool, before: bool) {
    if crate::ide::contains(current.id()) {
        return;
    }
    let Some(wrapper) = (unsafe { current.superview() }) else {
        return;
    };
    let mtm = current.mtm();
    let frame = wrapper.bounds();
    let new_view = divider(mtm, frame, vertical);
    let existing_slot = NSView::initWithFrame(NSView::alloc(mtm), half_frame(frame, vertical));
    let new_slot = slot(mtm, half_frame(frame, vertical), &current.live_directory());
    let Some(current_view) = (unsafe { Retained::retain(std::ptr::from_ref(current).cast_mut()) })
    else {
        return;
    };
    current.removeFromSuperview();
    fit(&existing_slot, &current_view);
    if before {
        new_view.addArrangedSubview(&new_slot);
        new_view.addArrangedSubview(&existing_slot);
    } else {
        new_view.addArrangedSubview(&existing_slot);
        new_view.addArrangedSubview(&new_slot);
    }
    fit(&wrapper, &new_view);
    equalize(&new_view);
    if let Some(new_panel) = terminal_views(&new_slot).first() {
        new_panel.focus();
    }
    super::snapshot::save_soon();
}

pub(crate) fn cycle_focus(current: &TerminalView, forward: bool) {
    let Some(root) = tabs_for(current)
        .and_then(|tabs| tabs.selectedTabViewItem())
        .and_then(|tab| tab.view(current.mtm()))
    else {
        return;
    };
    let panes = terminal_views(&root);
    let Some(index) = panes.iter().position(|view| std::ptr::eq(&**view, current)) else {
        return;
    };
    let offset = if forward { 1 } else { panes.len() - 1 };
    panes[(index + offset) % panes.len()].focus();
}

pub(crate) fn refresh_focus(window: &NSWindow) {
    let Some(root) = window
        .contentView()
        .and_then(|view| view.downcast::<NSTabView>().ok())
        .and_then(|tabs| tabs.selectedTabViewItem())
        .and_then(|tab| tab.view(window.mtm()))
    else {
        return;
    };
    let responder = window.firstResponder();
    for pane in terminal_views(&root) {
        let view: &objc2_app_kit::NSResponder = &pane;
        pane.set_focused(
            responder
                .as_deref()
                .is_some_and(|active| std::ptr::eq(active, view)),
        );
    }
}

pub(crate) fn close_panel(current: &TerminalView) {
    if crate::ide::request_return(current.id()) {
        return;
    }
    let Some(tabs) = tabs_for(current) else {
        return;
    };
    let Some(leaf) = (unsafe { current.superview() }) else {
        return;
    };
    if let Some(split) =
        unsafe { leaf.superview() }.and_then(|view| view.downcast::<NSSplitView>().ok())
    {
        let Some(parent) = (unsafe { split.superview() }) else {
            return;
        };
        let Some(sibling) = split
            .arrangedSubviews()
            .iter()
            .find(|view| !std::ptr::eq(&**view, &*leaf))
        else {
            return;
        };
        let Some(next) = terminal_views(&sibling).into_iter().next() else {
            return;
        };
        let Some(survivor) = sibling.subviews().firstObject() else {
            return;
        };
        survivor.removeFromSuperview();
        split.removeFromSuperview();
        fit(&parent, &survivor);
        next.focus();
    } else if let Some(tab) = tabs.selectedTabViewItem() {
        if tabs.numberOfTabViewItems() == 1 {
            if let Some(window) = tabs.window() {
                window.performClose(None);
            }
        } else {
            tabs.removeTabViewItem(&tab);
        }
    }
    if let Some(session) = current.session() {
        session.close();
    }
    super::snapshot::save_soon();
}

pub(crate) fn terminal_views(view: &NSView) -> Vec<Retained<TerminalView>> {
    let mut result = Vec::new();
    let subviews = view.subviews();
    for index in 0..subviews.count() {
        let child = subviews.objectAtIndex(index);
        if child.isHidden() {
            continue;
        }
        match child.downcast::<TerminalView>() {
            Ok(terminal) => result.push(terminal),
            Err(container) => result.extend(terminal_views(&container)),
        }
    }
    result
}

pub(super) fn slot(mtm: MainThreadMarker, frame: NSRect, directory: &Path) -> Retained<NSView> {
    let slot = NSView::initWithFrame(NSView::alloc(mtm), frame);
    let view = TerminalView::new(mtm, slot.bounds(), directory);
    fit(&slot, &view);
    slot
}
