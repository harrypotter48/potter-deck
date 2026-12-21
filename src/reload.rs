//! Apply `config.toml` at startup and whenever the file changes.
use std::cell::RefCell;
use std::time::{Duration, SystemTime};

use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2::rc::{Retained, Weak};
use objc2_app_kit::{NSApplication, NSWindow};
use objc2_foundation::NSString;
use potterdeck::config;

use crate::terminal_view::reload_all;
use crate::workspace::build_menus;

const POLL: Duration = Duration::from_millis(500);

thread_local! {
    static WINDOW: RefCell<Option<Weak<NSWindow>>> = const { RefCell::new(None) };
}

/// Reads the file before any window exists, so first paint already uses it.
pub(crate) fn load_initial() -> Vec<String> {
    let (loaded, warnings) = config::load();
    config::set(loaded);
    for warning in &warnings {
        eprintln!("PotterDeck: config.toml: {warning}");
    }
    warnings
}

pub(crate) fn watch(window: &Retained<NSWindow>, warnings: &[String]) {
    WINDOW.with(|slot| *slot.borrow_mut() = Some(Weak::new(&**window)));
    show_warnings(warnings);
    let mut seen: Option<SystemTime> = config::modified();
    let spawned = std::thread::Builder::new()
        .name("PotterDeck config".into())
        .spawn(move || {
            loop {
                std::thread::sleep(POLL);
                let now = config::modified();
                if now != seen {
                    seen = now;
                    DispatchQueue::main().exec_async(apply);
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("PotterDeck: no se pudo vigilar config.toml: {error}");
    }
}

fn apply() {
    let (loaded, warnings) = config::load();
    config::set(loaded);
    if let Some(mtm) = MainThreadMarker::new() {
        build_menus(&NSApplication::sharedApplication(mtm), mtm);
    }
    reload_all();
    crate::calendar_bar::reconfigure();
    WINDOW.with(|slot| {
        if let Some(window) = slot.borrow().as_ref().and_then(Weak::load) {
            crate::workspace::apply_window_style(&window);
        }
    });
    show_warnings(&warnings);
}

fn show_warnings(warnings: &[String]) {
    let text = match warnings {
        [] => String::new(),
        [only] => format!("config.toml: {only}"),
        [first, rest @ ..] => format!("config.toml: {first} (+{} más)", rest.len()),
    };
    WINDOW.with(|slot| {
        if let Some(window) = slot.borrow().as_ref().and_then(Weak::load) {
            window.setSubtitle(&NSString::from_str(&text));
        }
    });
}
