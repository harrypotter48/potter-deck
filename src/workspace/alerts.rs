//! Tells the user a command finished in a pane they are not looking at: a mark on its tab and a notification.
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSTabView, NSTabViewItem};
use objc2_foundation::{MainThreadMarker, NSString};
use potterdeck::session::Finished;

use super::{notify, running_tabs};

const PASSED: &str = "🟢 ";
const FAILED: &str = "🔴 ";

/// The tab's name without the mark this module adds.
pub(crate) fn plain_label(tab: &NSTabViewItem) -> String {
    let label = tab.label().to_string();
    strip(&label).to_owned()
}

fn strip(label: &str) -> &str {
    label
        .strip_prefix(PASSED)
        .or_else(|| label.strip_prefix(FAILED))
        .unwrap_or(label)
}

/// Removes the mark from a tab, for example once the user selects it.
pub(crate) fn clear(tab: &NSTabViewItem) {
    let label = tab.label().to_string();
    if strip(&label).len() != label.len() {
        tab.setLabel(&NSString::from_str(strip(&label)));
    }
}

/// A shell in pane `pane` finished `finished`.
pub(crate) fn command_finished(pane: u64, finished: &Finished) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(view) = crate::terminal_view::find(pane) else { return };
    let Some(tabs) = running_tabs() else { return };
    let Some(tab) = tab_of(&tabs, &view) else { return };
    let selected = tabs
        .selectedTabViewItem()
        .is_some_and(|current| std::ptr::eq(&*current, &*tab));
    let window_in_front = NSApplication::sharedApplication(mtm).isActive()
        && view.window().is_some_and(|window| window.isKeyWindow());
    if selected && window_in_front {
        return;
    }
    if !selected {
        clear(&tab);
        let mark = if finished.code == Some(0) { PASSED } else { FAILED };
        tab.setLabel(&NSString::from_str(&format!("{mark}{}", tab.label())));
    }
    let after = potterdeck::config::current().notify_after;
    if after > 0 && finished.duration.as_secs() >= after {
        notify::post(&plain_label(&tab), &summary(finished));
    }
}

fn tab_of(tabs: &NSTabView, view: &objc2_app_kit::NSView) -> Option<Retained<NSTabViewItem>> {
    let mut ancestor = unsafe { view.superview() };
    while let Some(current) = ancestor {
        for tab in tabs.tabViewItems().iter() {
            if tab
                .view(tabs.mtm())
                .is_some_and(|root| std::ptr::eq(&*root, &*current))
            {
                return Some(tab);
            }
        }
        ancestor = unsafe { current.superview() };
    }
    None
}

fn summary(finished: &Finished) -> String {
    let seconds = finished.duration.as_secs();
    let time = if seconds >= 60 {
        format!("{} min {} s", seconds / 60, seconds % 60)
    } else {
        format!("{seconds} s")
    };
    let result = match finished.code {
        Some(0) => "terminó bien".to_owned(),
        Some(code) => format!("falló (código {code})"),
        None => "terminó".to_owned(),
    };
    let command = if finished.command.is_empty() { "comando" } else { &finished.command };
    format!("{command} · {result} · {time}")
}
