//! Manage PotterDeck's outer workspace tabs and their labels.
use super::{
    panels::{slot, terminal_views},
    tabs_for,
};
use crate::terminal_view::{TerminalView, rect};
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSEvent, NSTabView, NSTabViewItem, NSTextField, NSView,
};
use objc2_foundation::NSString;

define_class!(
    #[unsafe(super(NSTabView))]
    #[thread_kind = MainThreadOnly]
    pub(super) struct WorkspaceTabs;

    impl WorkspaceTabs {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if event.clickCount() == 2
                && let Some(tab) = self.tabViewItemAtPoint(self.convertPoint_fromView(event.locationInWindow(), None))
            {
                self.selectTabViewItem(Some(&tab));
                prompt_tab_name(&tab, self.mtm());
                return;
            }
            let _: () = unsafe { msg_send![super(self), mouseDown: event] };
        }
    }
);
pub(crate) fn new_tab(current: &TerminalView) {
    let Some(tabs) = tabs_for(current) else {
        return;
    };
    let label = format!("Terminal {}", tabs.numberOfTabViewItems() + 1);
    let panel = slot(current.mtm(), tabs.contentRect(), &current.live_directory());
    insert_tab(&tabs, &label, &panel);
    super::snapshot::save_soon();
}

pub(crate) fn rename_selected_tab(current: &TerminalView) {
    if let Some(tab) = tabs_for(current).and_then(|tabs| tabs.selectedTabViewItem()) {
        prompt_tab_name(&tab, current.mtm());
    }
}

fn prompt_tab_name(tab: &NSTabViewItem, mtm: MainThreadMarker) {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str("Renombrar pestaña"));
    alert.addButtonWithTitle(&NSString::from_str("Guardar"));
    let cancel = alert.addButtonWithTitle(&NSString::from_str("Cancelar"));
    cancel.setKeyEquivalent(&NSString::from_str("\u{1b}"));
    let field = NSTextField::textFieldWithString(&NSString::from_str(&super::alerts::plain_label(tab)), mtm);
    field.setEditable(true);
    field.setFrame(rect(0.0, 0.0, 260.0, 24.0));
    alert.setAccessoryView(Some(&field));
    alert.window().setInitialFirstResponder(Some(&field));
    if alert.runModal() == NSAlertFirstButtonReturn {
        set_tab_name(tab, &field.stringValue().to_string());
    }
}

pub(crate) fn set_tab_name(tab: &NSTabViewItem, name: &str) {
    let name = name.trim();
    if !name.is_empty() {
        tab.setLabel(&NSString::from_str(name));
        super::snapshot::save_soon();
    }
}

pub(super) fn insert_tab(tabs: &NSTabView, label: &str, view: &NSView) {
    let label = NSString::from_str(label);
    let identifier: &AnyObject = &label;
    let item =
        unsafe { NSTabViewItem::initWithIdentifier(NSTabViewItem::alloc(), Some(identifier)) };
    item.setLabel(&label);
    item.setView(Some(view));
    tabs.addTabViewItem(&item);
    tabs.selectTabViewItem(Some(&item));
    if let Some(first) = terminal_views(view).first() {
        first.focus();
    }
}

const SPACE_PREFIX: &str = "space:";

/// The `pensieve` workspace a tab belongs to; kept in the tab's identifier.
pub(crate) fn space_of(tab: &NSTabViewItem) -> Option<String> {
    let identifier = tab.identifier()?;
    let text = identifier.downcast_ref::<NSString>()?.to_string();
    text.strip_prefix(SPACE_PREFIX).map(str::to_owned)
}

pub(crate) fn set_space(tab: &NSTabViewItem, space: Option<&str>) {
    let identifier = NSString::from_str(&match space {
        Some(name) => format!("{SPACE_PREFIX}{name}"),
        None => tab.label().to_string(),
    });
    let identifier: &AnyObject = &identifier;
    unsafe { tab.setIdentifier(Some(identifier)) };
}
