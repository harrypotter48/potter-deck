#![allow(non_snake_case)] // Delegate method names match the generated AppKit traits.

use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use objc2::rc::{Retained, Weak};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType,
    NSMenuItem, NSSplitView, NSSplitViewDelegate, NSTabView, NSTabViewDelegate, NSTabViewItem, NSView,
    NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSRect, NSSize, NSString};
use potterdeck::layout::Saved;
use potterdeck::term::Control;

use crate::terminal_view::{TerminalView, rect};

#[path = "workspace/alerts.rs"]
pub(crate) mod alerts;
#[path = "workspace/commands.rs"]
pub(crate) mod commands;
#[path = "workspace/control.rs"]
mod control;
#[path = "workspace/layout.rs"]
mod layout;
#[path = "workspace/menus.rs"]
mod menus;
#[path = "workspace/palette.rs"]
pub(crate) mod palette;
#[path = "workspace/notify.rs"]
mod notify;
#[path = "workspace/panels.rs"]
mod panels;
#[path = "workspace/wand.rs"]
mod wand;
#[path = "workspace/snapshot.rs"]
pub(crate) mod snapshot;
#[path = "workspace/tabs.rs"]
pub(crate) mod tabs;
pub(crate) use control::shell_env;
pub(crate) use layout::fit;
pub(crate) use menus::build_menus;
use layout::{container, divider, divider_margin, equalize, half_frame, split_extent};
use panels::slot;
pub(crate) use panels::{close_panel, cycle_focus, refresh_focus, split, terminal_views};
use tabs::{WorkspaceTabs, insert_tab};
pub(crate) use tabs::{new_tab, rename_selected_tab};

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn applicationShouldTerminateAfterLastWindowClosed(&self, _app: &NSApplication) -> bool {
            true
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn applicationWillTerminate(&self, _notification: &NSNotification) {
            snapshot::save_on_exit();
            control::stop();
        }
    }

    impl AppDelegate {
        #[unsafe(method(potterSelectTab:))]
        fn select_tab(&self, sender: &NSMenuItem) {
            palette::select_number(sender.tag());
        }

        #[unsafe(method(potterPalette:))]
        fn open_palette(&self, _sender: Option<&objc2::runtime::AnyObject>) {
            palette::toggle(self.mtm());
        }
    }

    unsafe impl NSTabViewDelegate for AppDelegate {
        #[unsafe(method(tabView:didSelectTabViewItem:))]
        fn tabView_didSelectTabViewItem(&self, _tabs: &NSTabView, tab: Option<&NSTabViewItem>) {
            if let Some(tab) = tab {
                alerts::clear(tab);
            }
            if let Some(view) = tab.and_then(|tab| tab.view(self.mtm()))
                && let Some(first) = terminal_views(&view).first()
            {
                first.focus();
            }
        }
    }

    unsafe impl NSSplitViewDelegate for AppDelegate {
        #[unsafe(method(splitView:constrainMinCoordinate:ofSubviewAt:))]
        fn splitView_constrainMinCoordinate_ofSubviewAt(
            &self,
            view: &NSSplitView,
            proposed: f64,
            _index: isize,
        ) -> f64 {
            proposed.max(divider_margin(view))
        }

        #[unsafe(method(splitView:constrainMaxCoordinate:ofSubviewAt:))]
        fn splitView_constrainMaxCoordinate_ofSubviewAt(
            &self,
            view: &NSSplitView,
            proposed: f64,
            _index: isize,
        ) -> f64 {
            proposed.min(split_extent(view) - view.dividerThickness() - divider_margin(view))
        }
    }
);

thread_local! {
    static DELEGATE: std::cell::OnceCell<Retained<AppDelegate>> = const { std::cell::OnceCell::new() };
    static TABS: std::cell::RefCell<Option<Weak<NSTabView>>> = const { std::cell::RefCell::new(None) };
}

pub(crate) struct Workspace {
    pub(crate) app: Retained<NSApplication>,
    pub(crate) window: Retained<NSWindow>,
    pub(crate) tabs: Retained<NSTabView>,
    _control: Rc<Control>,
}

impl Workspace {
    /// `restore` rebuilds a saved layout; otherwise `directories` decide the first tab.
    pub(crate) fn new(
        mtm: MainThreadMarker,
        directories: &[PathBuf],
        restore: Option<&Saved>,
    ) -> io::Result<Self> {
        let control = control::attach()?;
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        let delegate: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(mtm), init] };
        let _ = DELEGATE.with(|slot| slot.set(delegate.clone()));
        app.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*delegate)));
        build_menus(&app, mtm);

        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(0.0, 0.0, 1120.0, 720.0),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str("PotterDeck"));
        window.setContentMinSize(NSSize::new(400.0, 270.0));
        window.center();
        apply_window_style(&window);

        let tabs: Retained<WorkspaceTabs> = unsafe {
            msg_send![WorkspaceTabs::alloc(mtm), initWithFrame: rect(0.0, 0.0, 1120.0, 720.0)]
        };
        tabs.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*delegate)));
        let tabs = tabs.into_super();
        let frame = rect(0.0, 0.0, 1120.0, 720.0);
        let content = crate::calendar_bar::install(mtm, &tabs, frame);
        window.setContentView(Some(&content));
        TABS.with(|state| *state.borrow_mut() = Some(Weak::new(&*tabs)));

        let area = tabs.contentRect();
        if let Some(saved) = restore {
            for tab in &saved.tabs {
                snapshot::insert(&tabs, tab);
            }
            if let Ok(index) = isize::try_from(saved.selected) {
                tabs.selectTabViewItemAtIndex(index);
            }
        } else {
            let label = if directories.len() == 4 { "mbv2" } else { "Terminal" };
            insert_tab(&tabs, label, &container(mtm, area, &grid(mtm, area, directories)));
        }
        Ok(Self {
            app,
            window,
            tabs,
            _control: control,
        })
    }

    pub(crate) fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
        self.app.activate();
        if let Some(view) = self
            .tabs
            .selectedTabViewItem()
            .and_then(|tab| tab.view(self.tabs.mtm()))
            && let Some(first) = terminal_views(&view).first()
        {
            first.focus();
        }
    }
}

/// One directory gives one panel; two give a row; three or four give a 2 × 2 grid.
fn grid(mtm: MainThreadMarker, area: NSRect, directories: &[PathBuf]) -> Retained<NSView> {
    let columns = |frame: NSRect, pair: &[PathBuf]| {
        let row = divider(mtm, frame, true);
        for directory in pair {
            row.addArrangedSubview(&slot(mtm, half_frame(frame, true), directory));
        }
        equalize(&row);
        row
    };
    match directories {
        [] | [_] => slot(mtm, area, directories.first().map_or(Path::new("/"), PathBuf::as_path)),
        [_, _] => columns(area, directories).into_super(),
        _ => {
            let root = divider(mtm, area, false);
            let row_frame = half_frame(area, false);
            root.addArrangedSubview(&container(mtm, row_frame, &columns(row_frame, &directories[..2])));
            let bottom = match &directories[2..] {
                [only] => slot(mtm, row_frame, only),
                pair => columns(row_frame, pair).into_super(),
            };
            root.addArrangedSubview(&container(mtm, row_frame, &bottom));
            equalize(&root);
            root.into_super()
        }
    }
}

pub(crate) fn running_tabs() -> Option<Retained<NSTabView>> {
    TABS.with(|state| state.borrow().as_ref().and_then(Weak::load))
}

fn tabs_for(_panel: &TerminalView) -> Option<Retained<NSTabView>> {
    // La vista de contenido es un contenedor con la barra del calendario (spec 018), no el NSTabView.
    running_tabs()
}

const BLUR_ID: &str = "potterdeck-blur";

/// Applies `[window] opacity` and `blur`: a clear window, with a vibrancy layer behind the content when asked.
pub(crate) fn apply_window_style(window: &NSWindow) {
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSColor, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
        NSUserInterfaceItemIdentification, NSVisualEffectState, NSVisualEffectView, NSWindowOrderingMode,
    };
    let config = potterdeck::config::current();
    let clear = config.window_opacity < 1.0;
    window.setOpaque(!clear);
    let background = if clear { NSColor::clearColor() } else { NSColor::windowBackgroundColor() };
    window.setBackgroundColor(Some(&background));
    let (Some(content), Some(mtm)) = (window.contentView(), MainThreadMarker::new()) else { return };
    let Some(frame) = (unsafe { content.superview() }) else { return };
    let existing = frame
        .subviews()
        .iter()
        .find(|view| view.identifier().is_some_and(|id| id.to_string() == BLUR_ID));
    if clear && config.window_blur {
        if existing.is_some() {
            return;
        }
        let effect = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), content.frame());
        effect.setIdentifier(Some(&NSString::from_str(BLUR_ID)));
        effect.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
        effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        effect.setState(NSVisualEffectState::Active);
        effect.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        frame.addSubview_positioned_relativeTo(&effect, NSWindowOrderingMode::Below, Some(&content));
    } else if let Some(view) = existing {
        view.removeFromSuperview();
    }
}

/// Shows a system notification (used by the background update check).
pub(crate) fn announce(message: &str) {
    notify::post("PotterDeck", message);
}
