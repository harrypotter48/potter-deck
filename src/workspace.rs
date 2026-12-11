#![allow(non_snake_case)] // Delegate method names match the generated AppKit traits.

use std::io;
use std::path::PathBuf;
use std::rc::Rc;

use objc2::rc::{Retained, Weak};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType,
    NSSplitView, NSSplitViewDelegate, NSTabView, NSTabViewDelegate, NSTabViewItem, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSSize, NSString};
use potterdeck::term::Control;

use crate::terminal_view::{TerminalView, rect};

#[path = "workspace/control.rs"]
mod control;
#[path = "workspace/layout.rs"]
mod layout;
#[path = "workspace/menus.rs"]
mod menus;
#[path = "workspace/panels.rs"]
mod panels;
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
            control::stop();
        }
    }

    unsafe impl NSTabViewDelegate for AppDelegate {
        #[unsafe(method(tabView:didSelectTabViewItem:))]
        fn tabView_didSelectTabViewItem(&self, _tabs: &NSTabView, tab: Option<&NSTabViewItem>) {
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
    pub(crate) fn new(mtm: MainThreadMarker, directories: &[PathBuf; 4]) -> io::Result<Self> {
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

        let tabs: Retained<WorkspaceTabs> = unsafe {
            msg_send![WorkspaceTabs::alloc(mtm), initWithFrame: rect(0.0, 0.0, 1120.0, 720.0)]
        };
        tabs.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*delegate)));
        window.setContentView(Some(&tabs));
        let tabs = tabs.into_super();
        TABS.with(|state| *state.borrow_mut() = Some(Weak::new(&*tabs)));

        let area = tabs.contentRect();
        let root = divider(mtm, area, false);
        let row_frame = half_frame(area, false);
        let top_row = divider(mtm, row_frame, true);
        let bottom_row = divider(mtm, row_frame, true);
        for (row, pair) in [&top_row, &bottom_row]
            .into_iter()
            .zip(directories.chunks_exact(2))
        {
            for directory in pair {
                row.addArrangedSubview(&slot(mtm, half_frame(row_frame, true), directory));
            }
            equalize(row);
            root.addArrangedSubview(&container(mtm, row_frame, row));
        }
        equalize(&root);
        insert_tab(&tabs, "mbv2", &container(mtm, area, &root));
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

pub(crate) fn running_tabs() -> Option<Retained<NSTabView>> {
    TABS.with(|state| state.borrow().as_ref().and_then(Weak::load))
}

fn tabs_for(panel: &TerminalView) -> Option<Retained<NSTabView>> {
    panel.window()?.contentView()?.downcast().ok()
}
