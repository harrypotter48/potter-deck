//! Build PotterDeck's native menu bar and register its shortcuts.
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, runtime::Sel, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::NSString;
use potterdeck::config::{self, Action, Shortcut};

pub(crate) fn build_menus(app: &NSApplication, mtm: MainThreadMarker) {
    let config = config::current();
    let fixed = |key| Shortcut {
        key,
        shift: false,
        option: false,
        control: false,
    };
    let main = NSMenu::new(mtm);
    let app_menu = menu(&main, "PotterDeck", mtm);
    add(&app_menu, "Salir de PotterDeck", sel!(terminate:), fixed('q'));
    let edit = menu(&main, "Edición", mtm);
    add(&edit, "Copiar", sel!(copy:), fixed('c'));
    add(&edit, "Pegar", sel!(paste:), fixed('v'));
    let panels = menu(&main, "Paneles", mtm);
    for action in Action::ALL {
        let (title, selector) = match action {
            Action::NewTab => ("Nueva pestaña", sel!(potterNewTab:)),
            Action::RenameTab => ("Renombrar pestaña", sel!(potterRenameTab:)),
            Action::ClosePanel => ("Cerrar panel", sel!(potterClosePanel:)),
            Action::ReturnFromIde => ("Volver a los splits", sel!(potterReturnFromIde:)),
            Action::SplitRight => ("Dividir a la derecha", sel!(potterSplitRight:)),
            Action::SplitDown => ("Dividir hacia abajo", sel!(potterSplitDown:)),
            Action::NextPanel => ("Ir al siguiente panel", sel!(potterNextPanel:)),
            Action::PreviousPanel => ("Ir al panel anterior", sel!(potterPreviousPanel:)),
            Action::Palette => ("Paleta de comandos", sel!(potterPalette:)),
        };
        let item = add(&panels, title, selector, config.shortcut(action));
        if action == Action::Palette {
            target_delegate(&item);
        }
    }
    let tabs = menu(&main, "Pestañas", mtm);
    for number in 1..=9u8 {
        let title = if number == 9 { "Última pestaña".to_owned() } else { format!("Ir a la pestaña {number}") };
        let key = char::from(b'0' + number);
        let item = add(&tabs, &title, sel!(potterSelectTab:), fixed(key));
        item.setTag(isize::from(number));
        target_delegate(&item);
    }
    app.setMainMenu(Some(&main));
}

fn menu(main: &NSMenu, title: &str, mtm: MainThreadMarker) -> Retained<NSMenu> {
    let item = NSMenuItem::new(mtm);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
    item.setTitle(&NSString::from_str(title));
    item.setSubmenu(Some(&menu));
    main.addItem(&item);
    menu
}

/// Routes the item to the app delegate so it works whichever view has the focus.
fn target_delegate(item: &NSMenuItem) {
    if let Some(delegate) = super::DELEGATE.with(|slot| slot.get().cloned()) {
        unsafe { item.setTarget(Some(&*delegate)) };
    }
}

fn add(menu: &NSMenu, title: &str, action: Sel, shortcut: Shortcut) -> Retained<NSMenuItem> {
    let item = unsafe {
        menu.addItemWithTitle_action_keyEquivalent(
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(&shortcut.key.to_string()),
        )
    };
    let mut mask = NSEventModifierFlags::Command;
    for (on, flag) in [
        (shortcut.shift, NSEventModifierFlags::Shift),
        (shortcut.option, NSEventModifierFlags::Option),
        (shortcut.control, NSEventModifierFlags::Control),
    ] {
        if on {
            mask |= flag;
        }
    }
    item.setKeyEquivalentModifierMask(mask);
    item
}
