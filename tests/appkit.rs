// Live macOS window scenarios for 001-mbv2-splits.
#[path = "support/editor.rs"]
mod editor;
#[path = "../src/calendar_bar.rs"]
mod calendar_bar;
#[path = "../src/ide.rs"]
mod ide;
#[path = "../src/terminal_view.rs"]
mod terminal_view;
#[path = "../src/workspace.rs"]
mod workspace;

use std::collections::HashSet;
use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::point_to_viewport;
use objc2::{MainThreadMarker, rc::autoreleasepool, sel};
use objc2_app_kit::{
    NSBitmapImageFileType, NSEvent, NSEventModifierFlags, NSEventType, NSPasteboard,
    NSPasteboardTypeString, NSSplitView,
};
use objc2_foundation::{NSDictionary, NSPoint, NSSize, NSString};

/// Same orientation, ratios within 1 %, same directories; collects the directories seen.
fn same_shape(
    left: &potterdeck::layout::Node,
    right: &potterdeck::layout::Node,
    found: &mut Vec<std::path::PathBuf>,
) -> bool {
    use potterdeck::layout::Node;
    match (left, right) {
        (Node::Pane(a), Node::Pane(b)) => {
            found.push(a.clone());
            a == b
        }
        (
            Node::Split { vertical: va, ratio: ra, first: fa, second: sa },
            Node::Split { vertical: vb, ratio: rb, first: fb, second: sb },
        ) => va == vb && ra.abs_diff(*rb) <= 10 && same_shape(fa, fb, found) && same_shape(sa, sb, found),
        _ => false,
    }
}

fn main() {
    if potterdeck::term::invoked_as_command() {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        if let Err(error) = potterdeck::term::run_command(&args) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join(".zshrc"), "PROMPT='> '\n").unwrap();
    let directories: [std::path::PathBuf; 4] = std::array::from_fn(|index| {
        let directory = root.path().join(index.to_string());
        fs::create_dir(&directory).unwrap();
        directory
    });
    // This dedicated harness sets its temporary shell configuration before creating any threads.
    unsafe {
        std::env::set_var("ZDOTDIR", root.path());
        std::env::set_var("XDG_CONFIG_HOME", root.path().join("fresh-config"));
        std::env::set_var("XDG_DATA_HOME", root.path().join("fresh-data"));
        std::env::set_var("XDG_CACHE_HOME", root.path().join("fresh-cache"));
        std::env::set_var("XDG_STATE_HOME", root.path().join("fresh-state"));
    };

    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().unwrap();
        let workspace = workspace::Workspace::new(mtm, &directories[..], None).unwrap();
        workspace.app.finishLaunching();
        workspace.show();
        let tab = workspace.tabs.selectedTabViewItem().unwrap();
        assert_eq!(tab.label().to_string(), "mbv2");
        let root_view = tab.view(mtm).unwrap();
        workspace.window.layoutIfNeeded();
        let panes = workspace::terminal_views(&root_view);

        // RF-2.H1: all four visible views have independent PTYs and form a 2 × 2 grid.
        assert_eq!(panes.len(), 4);
        let pids: HashSet<_> = panes
            .iter()
            .map(|pane| pane.session().unwrap().pid)
            .collect();
        assert_eq!(pids.len(), 4);

        // 004-restore RF-1/RF-2: the live 2 × 2 grid is captured and rebuilt with the same shape.
        let saved = workspace::snapshot::capture().unwrap();
        assert_eq!(saved.tabs.len(), 1);
        assert_eq!(saved.tabs[0].label, "mbv2");
        let rebuilt = workspace::snapshot::build(mtm, workspace.tabs.contentRect(), &saved.tabs[0].root);
        let again = workspace::snapshot::node(&rebuilt).unwrap();
        let mut found = Vec::new();
        assert!(same_shape(&saved.tabs[0].root, &again, &mut found));
        let expected: HashSet<_> = directories.iter().map(|d| d.canonicalize().unwrap()).collect();
        let found: HashSet<_> = found.into_iter().map(|d| d.canonicalize().unwrap()).collect();
        assert_eq!(found, expected, "layout directories");
        assert!(matches!(&saved.tabs[0].root, potterdeck::layout::Node::Split { vertical: false, .. }));
        // RF-1: leaving writes layout.txt (a lone plain tab would delete it instead).
        let layout_file = root.path().join("layout.txt");
        unsafe { std::env::set_var("POTTERDECK_LAYOUT", &layout_file) };
        workspace::snapshot::save_on_exit();
        let written = potterdeck::layout::Saved::parse(&fs::read_to_string(&layout_file).unwrap()).unwrap();
        assert_eq!(written, saved);
        unsafe { std::env::remove_var("POTTERDECK_LAYOUT") };
        let frames: Vec<_> = panes
            .iter()
            .map(|pane| pane.convertRect_toView(pane.bounds(), None))
            .collect();
        assert!(
            frames
                .iter()
                .all(|frame| frame.size.width > 100.0 && frame.size.height > 100.0),
            "{frames:?}"
        );
        assert_eq!(frames[0].origin.y, frames[1].origin.y);
        assert_eq!(frames[2].origin.y, frames[3].origin.y);
        assert_ne!(frames[0].origin.y, frames[2].origin.y);
        assert_ne!(frames[0].origin.x, frames[1].origin.x);
        assert_eq!(frames[0].origin.x, frames[2].origin.x);

        // RF-3.H1: AppKit dispatch resolves navigation through the active responder.
        let (upper, lower) = if frames[0].origin.y > frames[2].origin.y {
            (&panes[0], &panes[2])
        } else {
            (&panes[2], &panes[0])
        };
        if std::env::var_os("POTTERDECK_TEST_IDE").is_some() {
            editor::verify(&workspace, &root_view, lower, &panes);
        }
        upper.focus();
        assert!(has_focus(&workspace, upper));
        let responder = workspace.window.firstResponder().unwrap();
        assert!(unsafe {
            workspace
                .app
                .sendAction_to_from(sel!(potterNextPanel:), Some(&responder), None)
        });
        assert!(!has_focus(&workspace, upper));

        // RF-4.H1, RF-4.F1: use a real named macOS pasteboard without disturbing the user's clipboard.
        const MARKER: &str = "PotterDeck: áéí · 🪄";
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        let string_type = unsafe { NSPasteboardTypeString };
        pasteboard.setString_forType(&NSString::from_str("previous"), string_type);
        assert!(!upper.copy_to(&pasteboard));
        assert_eq!(
            pasteboard.stringForType(string_type).unwrap().to_string(),
            "previous"
        );
        upper.focus();
        let source = upper.session().unwrap();
        source.write(format!("stty -echo; printf '%s\\n' '{MARKER}'\r").into_bytes());
        let marker = locate_marker(source, MARKER);
        source.select(marker, Side::Left, Some(SelectionType::Simple));
        let end = Point::new(
            marker.line,
            Column(marker.column.0 + MARKER.chars().count()),
        );
        source.select(end, Side::Left, None);
        assert!(upper.copy_to(&pasteboard));
        assert_eq!(
            pasteboard.stringForType(string_type).unwrap().to_string(),
            MARKER
        );
        lower.focus();
        assert!(has_focus(&workspace, lower));
        let destination = lower.session().unwrap();
        destination.write(
            b"print ready > ready; read -r captured; print -r -- \"$captured\" > result\r".to_vec(),
        );
        wait_for(|| destination.directory.join("ready").exists().then_some(()));
        assert!(lower.paste_from(&pasteboard));
        destination.write(b"\r".to_vec());
        let captured = wait_for(|| {
            fs::read_to_string(destination.directory.join("result"))
                .ok()
                .filter(|s| s.ends_with('\n'))
        });
        assert_eq!(captured.trim_end(), MARKER);
        assert!(!source.directory.join("result").exists());
        pasteboard.clearContents();

        // RF-2.E1, RF-2.F1: changing a divider reaches the PTY and preserves all four PIDs.
        let split_root = root_view
            .subviews()
            .firstObject()
            .unwrap()
            .downcast::<NSSplitView>()
            .unwrap();
        let first_row = split_root
            .arrangedSubviews()
            .objectAtIndex(0)
            .subviews()
            .firstObject()
            .unwrap()
            .downcast::<NSSplitView>()
            .unwrap();
        let first = panes[0].session().unwrap();
        first.write(b"stty size > before\r".to_vec());
        let read_size = |name| {
            let contents = fs::read_to_string(first.directory.join(name)).ok()?;
            contents.ends_with('\n').then_some(contents)
        };
        let before = wait_for(|| read_size("before"));
        drag_divider(&workspace, &first_row, 300.0);
        first.write(b"stty size > divider\r".to_vec());
        assert_ne!(before, wait_for(|| read_size("divider")));
        drag_divider(&workspace, &first_row, 1.0);
        assert!(
            first_row
                .arrangedSubviews()
                .objectAtIndex(0)
                .frame()
                .size
                .width
                >= 70.0
        );
        workspace.window.setContentSize(NSSize::new(950.0, 610.0));
        workspace.window.layoutIfNeeded();
        first.write(b"stty size > after\r".to_vec());
        let after = wait_for(|| read_size("after"));
        assert_ne!(before, after);
        assert_eq!(
            panes
                .iter()
                .map(|pane| pane.session().unwrap().pid)
                .collect::<HashSet<_>>(),
            pids
        );

        drag_divider(&workspace, &first_row, first_row.bounds().size.width / 2.0);
        root_view.displayIfNeeded();
        if let Some(path) = std::env::var_os("POTTERDECK_TEST_PNG") {
            let bounds = root_view.bounds();
            let bitmap = root_view
                .bitmapImageRepForCachingDisplayInRect(bounds)
                .unwrap();
            root_view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
            let png = unsafe {
                bitmap.representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::new(),
                )
            }
            .unwrap();
            assert!(png.writeToFile_atomically(&NSString::from_str(&path.to_string_lossy()), true));
        }

        let target: &objc2::runtime::AnyObject = lower;
        assert!(unsafe {
            workspace
                .app
                .sendAction_to_from(sel!(potterSplitDown:), Some(target), None)
        });
        let panels = workspace::terminal_views(&root_view);
        assert_eq!(panels.len(), 5);
        assert!(pids.iter().all(|pid| {
            panels
                .iter()
                .any(|panel| panel.session().unwrap().pid == *pid)
        }));
        let added = panels
            .iter()
            .find(|pane| !pids.contains(&pane.session().unwrap().pid))
            .unwrap();
        assert_exclusive_focus(&workspace, &panels, added);
        click_panel(&workspace, upper);
        assert_exclusive_focus(&workspace, &panels, upper);
        let responder = workspace.window.firstResponder().unwrap();
        assert!(unsafe {
            workspace
                .app
                .sendAction_to_from(sel!(potterNextPanel:), Some(&responder), None)
        });
        let index = panels
            .iter()
            .position(|pane| std::ptr::eq(&**pane, &**upper))
            .unwrap();
        assert_exclusive_focus(&workspace, &panels, &panels[(index + 1) % panels.len()]);
        let added_pid = added.session().unwrap().pid;
        let target: &objc2::runtime::AnyObject = added;
        assert!(unsafe {
            workspace
                .app
                .sendAction_to_from(sel!(potterClosePanel:), Some(target), None)
        });
        let after_close = workspace::terminal_views(&root_view);
        assert_eq!(
            after_close
                .iter()
                .map(|pane| pane.session().unwrap().pid)
                .collect::<HashSet<_>>(),
            pids
        );
        assert!(has_focus(&workspace, lower));
        wait_for(|| {
            let running = std::process::Command::new("/bin/kill")
                .args(["-0", &added_pid.to_string()])
                .output()
                .unwrap()
                .status
                .success();
            (!running).then_some(())
        });

        let responder = workspace.window.firstResponder().unwrap();
        assert!(unsafe {
            workspace
                .app
                .sendAction_to_from(sel!(potterNewTab:), Some(&responder), None)
        });
        assert_eq!(workspace.tabs.numberOfTabViewItems(), 2);
        let responder = workspace.window.firstResponder().unwrap();
        assert!(unsafe {
            workspace
                .app
                .sendAction_to_from(sel!(potterClosePanel:), Some(&responder), None)
        });
        assert_eq!(workspace.tabs.numberOfTabViewItems(), 1);
        assert_eq!(
            workspace
                .tabs
                .selectedTabViewItem()
                .unwrap()
                .label()
                .to_string(),
            "mbv2"
        );
        let target: &objc2::runtime::AnyObject = &panes[0];
        assert!(unsafe {
            workspace
                .app
                .sendAction_to_from(sel!(potterClosePanel:), Some(target), None)
        });
        assert_eq!(workspace::terminal_views(&root_view).len(), 3);
        assert!(
            panes[1].bounds().size.width
                > workspace.window.contentView().unwrap().bounds().size.width / 2.0
        );
        assert!(has_focus(&workspace, &panes[1]));
        workspace::tabs::set_tab_name(&tab, "  mbv2 · desarrollo  ");
        workspace::tabs::set_tab_name(&tab, "   ");
        assert_eq!(
            workspace
                .tabs
                .selectedTabViewItem()
                .unwrap()
                .label()
                .to_string(),
            "mbv2 · desarrollo"
        );
        // 003-config RF-2.H1: a live reload restyles panes without touching their shells.
        let live = &panes[1];
        let session = live.session().unwrap();
        let (pid, columns_before) = (session.pid, session.terminal.lock().columns());
        let (reloaded, warnings) = potterdeck::config::parse(
            "[font]\nsize = 20\n[border]\ncolor = \"#ff0000\"\n[terminal]\nscrollback = 50\n[keys]\nnew_tab = \"cmd+opt+j\"\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        potterdeck::config::set(reloaded);
        workspace::build_menus(&workspace.app, mtm);
        terminal_view::reload_all();
        assert_eq!(live.session().unwrap().pid, pid);
        assert!(live.session().unwrap().alive());
        assert!(live.session().unwrap().terminal.lock().columns() < columns_before);
        let bounds = live.bounds();
        let image = live.bitmapImageRepForCachingDisplayInRect(bounds).unwrap();
        live.cacheDisplayInRect_toBitmapImageRep(bounds, &image);
        let edge = image.colorAtX_y(1, image.pixelsHigh() / 2).unwrap();
        assert!(
            edge.redComponent() > 0.8 && edge.blueComponent() < 0.3,
            "edge rgb {} {} {} focus {}",
            edge.redComponent(),
            edge.greenComponent(),
            edge.blueComponent(),
            has_focus(&workspace, live)
        );
        let item = workspace
            .app
            .mainMenu()
            .unwrap()
            .itemWithTitle(&NSString::from_str("Paneles"))
            .and_then(|menu| menu.submenu())
            .and_then(|menu| menu.itemWithTitle(&NSString::from_str("Nueva pestaña")))
            .unwrap();
        assert_eq!(item.keyEquivalent().to_string(), "j");
        assert!(item.keyEquivalentModifierMask().contains(NSEventModifierFlags::Option));
        potterdeck::config::set(potterdeck::config::Config::default());
        terminal_view::reload_all();
        // 005-control: geminio, accio, portus and evanesco on the live window.
        {
            use potterdeck::term::{Command, Direction, Focus};
            let run = |pane: u64, command| workspace::commands::run(pane, command);
            let root_view = workspace.tabs.selectedTabViewItem().unwrap().view(mtm).unwrap();
            let before = workspace::terminal_views(&root_view);
            let origin = before[0].clone();
            let origin_pid = origin.session().unwrap().pid;
            // A split or tab opens where the shell is now, not where it started.
            let moved = root.path().join("cd-target");
            fs::create_dir(&moved).unwrap();
            let moved = moved.canonicalize().unwrap();
            origin.session().unwrap().write(format!("cd '{}'\n", moved.display()).into_bytes());
            wait_for(|| (origin.live_directory().canonicalize().ok()? == moved).then_some(()));
            let known: Vec<u64> = workspace::terminal_views(&root_view).iter().map(|pane| pane.id()).collect();
            let newest_pane = |expected: usize| {
                let panes = workspace::terminal_views(&root_view);
                assert_eq!(panes.len(), expected);
                panes.into_iter().find(|pane| !known.contains(&pane.id())).unwrap()
            };
            workspace::split(&origin, true); // what ⌘D calls
            let fresh = newest_pane(known.len() + 1);
            assert_eq!(fresh.session().unwrap().directory.canonicalize().unwrap(), moved, "⌘D");
            workspace::close_panel(&fresh);
            run(origin.id(), Command::Split(Direction::Down)).unwrap(); // geminio
            let fresh = newest_pane(known.len() + 1);
            assert_eq!(fresh.session().unwrap().directory.canonicalize().unwrap(), moved, "geminio");
            workspace::close_panel(&fresh);
            assert_eq!(workspace::terminal_views(&root_view).len(), known.len());
            for (direction, expect_before) in [(Direction::Left, true), (Direction::Right, false)] {
                let count = workspace::terminal_views(&root_view).len();
                run(origin.id(), Command::Split(direction)).unwrap();
                workspace.window.layoutIfNeeded();
                let panes = workspace::terminal_views(&root_view);
                assert_eq!(panes.len(), count + 1, "{direction:?}");
                assert_eq!(origin.session().unwrap().pid, origin_pid);
                let fresh = panes.iter().find(|pane| pane.id() != origin.id() && !before.iter().any(|old| old.id() == pane.id()) && pane.session().is_some()).unwrap().clone();
                assert!(has_focus(&workspace, &fresh), "new panel takes focus");
                let fresh_x = fresh.convertRect_toView(fresh.bounds(), None).origin.x;
                let now_x = origin.convertRect_toView(origin.bounds(), None).origin.x;
                assert_eq!(fresh_x < now_x, expect_before, "{direction:?}: {fresh_x} vs {now_x}");
                // accio goes back toward the original panel, then close removes only the new one.
                let back = if expect_before { Direction::Right } else { Direction::Left };
                run(fresh.id(), Command::Focus(Focus::Toward(back))).unwrap();
                assert!(has_focus(&workspace, &origin), "accio {back:?}");
                run(fresh.id(), Command::Close).unwrap();
                assert_eq!(workspace::terminal_views(&root_view).len(), count);
            }
            // The edge has no neighbour: nothing changes and it is not an error.
            run(origin.id(), Command::Focus(Focus::Toward(Direction::Up))).unwrap();
            let tabs_before = workspace.tabs.numberOfTabViewItems();
            run(origin.id(), Command::NewTab).unwrap();
            assert_eq!(workspace.tabs.numberOfTabViewItems(), tabs_before + 1);
            assert_eq!(
                workspace.tabs.indexOfTabViewItem(&workspace.tabs.selectedTabViewItem().unwrap()),
                tabs_before
            );
            assert!(run(u64::MAX, Command::Close).is_err());
            // pensieve: a workspace is one tab with all its splits.
            {
                use potterdeck::term::Space;
                let tab_count = || workspace.tabs.numberOfTabViewItems();
                let selected = || {
                    workspace
                        .tabs
                        .indexOfTabViewItem(&workspace.tabs.selectedTabViewItem().unwrap())
                };
                let pane_in = |index: isize| {
                    let tab = workspace.tabs.tabViewItemAtIndex(index);
                    workspace::terminal_views(&tab.view(mtm).unwrap())[0].id()
                };
                let panes_in = |index: isize| {
                    let tab = workspace.tabs.tabViewItemAtIndex(index);
                    workspace::terminal_views(&tab.view(mtm).unwrap()).len()
                };
                let newest = tab_count() - 1;
                let first_panes = panes_in(0);
                // Untagged tabs have no space to save to or close.
                assert!(run(origin.id(), Command::Space(Space::Save(None))).is_err());
                assert!(run(origin.id(), Command::Space(Space::Close(None))).is_err());
                run(origin.id(), Command::Space(Space::Save(Some("alfa".into())))).unwrap();
                run(pane_in(newest), Command::Space(Space::Save(Some("beta".into())))).unwrap();
                assert_eq!(selected(), newest);
                // Open of an open space selects it and adds nothing.
                let count = tab_count();
                run(pane_in(newest), Command::Space(Space::Open("alfa".into()))).unwrap();
                assert_eq!((tab_count(), selected()), (count, 0));
                run(origin.id(), Command::Space(Space::Open("beta".into()))).unwrap();
                assert_eq!((tab_count(), selected()), (count, newest));
                // Closing another space from here keeps this tab selected.
                run(pane_in(newest), Command::Space(Space::Close(Some("alfa".into())))).unwrap();
                assert_eq!(tab_count(), count - 1);
                assert_eq!(selected(), newest - 1, "still on beta");
                // Reopening rebuilds every split in a new, selected tab.
                run(pane_in(newest - 1), Command::Space(Space::Open("alfa".into()))).unwrap();
                assert_eq!((tab_count(), selected()), (count, count - 1));
                assert_eq!(panes_in(count - 1), first_panes);
                let reopened = workspace.tabs.selectedTabViewItem().unwrap();
                assert_eq!(reopened.label().to_string(), "alfa");
                // Errors leave everything alone.
                assert!(run(pane_in(0), Command::Space(Space::Close(Some("nada".into())))).is_err());
                assert!(run(pane_in(0), Command::Space(Space::Open("nada".into()))).is_err());
                assert!(run(pane_in(0), Command::Space(Space::Open("../x".into()))).is_err());
                assert_eq!(tab_count(), count);
                // Without a name, close takes the invoking tab's own space.
                run(pane_in(count - 1), Command::Space(Space::Close(None))).unwrap();
                assert_eq!(tab_count(), count - 1);
            }
            // 006: ⌘1..9 and the command palette.
            {
                use objc2::sel;
                use potterdeck::term::Space;
                use workspace::palette::testing as palette;
                let tab_count = || workspace.tabs.numberOfTabViewItems();
                let selected = || {
                    workspace
                        .tabs
                        .indexOfTabViewItem(&workspace.tabs.selectedTabViewItem().unwrap())
                };
                workspace.tabs.selectTabViewItemAtIndex(0); // hidden tabs have no window
                let alive = workspace::terminal_views(
                    &workspace.tabs.tabViewItemAtIndex(0).view(mtm).unwrap(),
                )[0]
                .id();
                for _ in 0..3 {
                    if tab_count() < 3 {
                        workspace.tabs.selectTabViewItemAtIndex(0);
                        run(alive, Command::NewTab).unwrap();
                    }
                }
                assert!(tab_count() >= 3, "tabs: {} selected {}", tab_count(), selected());
                let last = tab_count() - 1;
                palette::select_number(1);
                assert_eq!(selected(), 0);
                palette::select_number(3);
                assert_eq!(selected(), 2);
                palette::select_number(9);
                assert_eq!(selected(), last, "⌘9 is the last tab");
                palette::select_number(2);
                let before = selected();
                palette::select_number(8); // missing tab: nothing happens
                assert_eq!(selected(), before);
                // The palette acts on the panel that had the focus.
                palette::select_number(1);
                let first_tab = workspace.tabs.selectedTabViewItem().unwrap();
                let root_view = first_tab.view(mtm).unwrap();
                let panel = workspace::terminal_views(&root_view)[0].clone();
                panel.focus();
                let panes = workspace::terminal_views(&root_view).len();
                let pids: Vec<_> = workspace::terminal_views(&root_view)
                    .iter()
                    .filter_map(|view| view.session().map(|session| session.pid))
                    .collect();
                palette::toggle(mtm);
                assert!(palette::is_open(), "⌘⇧P opens the palette");
                assert_eq!(palette::hint_of("Geminio · Dividir a la derecha").as_deref(), Some("⌘D"));
                let first_label = format!("Aparecer en: {}", first_tab.label());
                assert!(palette::titles().contains(&first_label), "{first_label}");
                if let Some(path) = std::env::var_os("POTTERDECK_PALETTE_PNG") {
                    let content = workspace.window.contentView().unwrap();
                    let bounds = content.bounds();
                    let bitmap = content.bitmapImageRepForCachingDisplayInRect(bounds).unwrap();
                    content.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
                    let png = unsafe {
                        bitmap.representationUsingType_properties(
                            NSBitmapImageFileType::PNG,
                            &NSDictionary::new(),
                        )
                    }
                    .unwrap();
                    assert!(png.writeToFile_atomically(&NSString::from_str(&path.to_string_lossy()), true));
                }
                palette::search("zzzz");
                assert!(palette::titles().is_empty());
                assert!(palette::press(sel!(insertNewline:)));
                assert!(palette::is_open(), "Enter without a match does nothing");
                assert_eq!(workspace::terminal_views(&root_view).len(), panes);
                assert!(palette::press(sel!(cancelOperation:)));
                assert!(!palette::is_open(), "Esc closes it");
                assert_eq!(workspace::terminal_views(&root_view).len(), panes);
                // A saved space shows up and "der" runs the same split as ⌘D.
                run(panel.id(), Command::Space(Space::Save(Some("paleta".into())))).unwrap();
                palette::toggle(mtm);
                palette::search("paleta");
                assert_eq!(palette::titles(), vec!["Pensieve · Ir a: paleta".to_owned()]);
                assert!(palette::press(sel!(cancelOperation:)));
                palette::toggle(mtm);
                palette::search("der");
                assert_eq!(palette::titles()[0], "Geminio · Dividir a la derecha");
                assert!(palette::press(sel!(insertNewline:)));
                assert!(!palette::is_open());
                assert_eq!(workspace::terminal_views(&root_view).len(), panes + 1);
                for (view, pid) in workspace::terminal_views(&root_view).iter().zip(&pids) {
                    assert_eq!(view.session().map(|session| session.pid), Some(*pid));
                }
            }
        }
        {
            // El scroll repinta la vista y recorre el historial.
            let live = workspace.tabs.selectedTabViewItem().unwrap().view(mtm).unwrap();
            let pane = workspace::terminal_views(&live).remove(0);
            let session = pane.session().unwrap();
            session.write(b"clear; seq 1 300\r".to_vec());
            wait_for(|| (session.terminal.lock().grid().history_size() > 100).then_some(()));
            pane.displayIfNeeded();
            assert!(!pane.needsDisplay());
            pane.scroll_lines(40);
            assert!(pane.needsDisplay(), "el scroll debe pedir repintado");
            assert_eq!(session.terminal.lock().grid().display_offset(), 40);
            pane.scroll_lines(-1000);
            assert_eq!(session.terminal.lock().grid().display_offset(), 0);
        }
        {
            // 009: a command that ends in a tab out of sight marks it; selecting the tab clears the mark.
            workspace.tabs.selectTabViewItemAtIndex(0);
            let other = workspace.tabs.tabViewItemAtIndex(1);
            let pane = workspace::terminal_views(&other.view(mtm).unwrap()).remove(0);
            let name = other.label().to_string();
            let ended = |code| potterdeck::session::Finished {
                command: "yarn test".into(),
                code: Some(code),
                duration: Duration::from_secs(3),
            };
            workspace::alerts::command_finished(pane.id(), &ended(1));
            assert_eq!(other.label().to_string(), format!("🔴 {name}"));
            workspace::alerts::command_finished(pane.id(), &ended(0));
            assert_eq!(other.label().to_string(), format!("🟢 {name}"), "la marca se reemplaza, no se acumula");
            assert_eq!(workspace::alerts::plain_label(&other), name);
            let saved = workspace::snapshot::capture_from(&workspace.tabs).unwrap();
            assert!(saved.tabs.iter().all(|tab| !tab.label.starts_with("🟢 ") && !tab.label.starts_with("🔴 ")));
            workspace.tabs.selectTabViewItemAtIndex(1);
            assert_eq!(other.label().to_string(), name, "seleccionar la pestaña quita la marca");
            // The tab in front is not marked.
            workspace::alerts::command_finished(pane.id(), &ended(1));
            assert_eq!(other.label().to_string(), name.to_string());
            workspace.tabs.selectTabViewItemAtIndex(0);
        }
        {
            // 008: a real key event reaches the program as the Kitty sequence it asked for.
            let live = workspace.tabs.selectedTabViewItem().unwrap().view(mtm).unwrap();
            let pane = workspace::terminal_views(&live).remove(0);
            let session = pane.session().unwrap();
            let out = tempfile::tempdir().unwrap();
            let file = out.path().join("keys");
            session.write(
                format!(
                    "stty raw -echo; printf '\\e[>1u'; dd bs=1 count=15 2>/dev/null | od -c > '{}'; stty sane\r",
                    file.display()
                )
                .into_bytes(),
            );
            let deadline = Instant::now() + Duration::from_secs(4);
            while Instant::now() < deadline && !session.terminal.lock().mode().contains(alacritty_terminal::term::TermMode::DISAMBIGUATE_ESC_CODES) {
                thread::sleep(Duration::from_millis(20));
            }
            if !session.terminal.lock().mode().contains(alacritty_terminal::term::TermMode::DISAMBIGUATE_ESC_CODES) {
                let term = session.terminal.lock();
                let text: String = (0..term.screen_lines()).map(|l| (0..term.columns()).map(|c| term.grid()[Point::new(alacritty_terminal::index::Line(l as i32), Column(c))].c).collect::<String>().trim_end().to_owned() + "\n").collect();
                panic!("sin modo; pantalla:\n{text}");
            }
            let key = |flags: NSEventModifierFlags| {
                NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                    NSEventType::KeyDown, NSPoint::new(0.0, 0.0), flags, 0.0, workspace.window.windowNumber(), None,
                    &NSString::from_str("\r"), &NSString::from_str("\r"), false, 36,
                ).unwrap()
            };
            pane.keyDown(&key(NSEventModifierFlags::Shift));
            pane.keyDown(&key(NSEventModifierFlags::Control));
            pane.keyDown(&key(NSEventModifierFlags::empty()));
            let seen = wait_for(|| fs::read_to_string(&file).ok().filter(|text| text.contains('\n') && text.len() > 20));
            let bytes: String = seen.lines().map(|line| line.split_whitespace().skip(1).collect::<Vec<_>>().join(" ")).filter(|line| !line.is_empty() && !line.chars().all(|c| c.is_ascii_digit())).collect::<Vec<_>>().join(" ");
            assert_eq!(bytes, "033 [ 1 3 ; 2 u 033 [ 1 3 ; 5 u \\r", "teclas reales: {seen}");
        }
        {
            // 007: opacity and blur reach the real window and views.
            let blur_views = || {
                let content = workspace.window.contentView().unwrap();
                let frame = unsafe { content.superview() }.unwrap();
                frame.subviews().iter().filter(|view| objc2_app_kit::NSUserInterfaceItemIdentification::identifier(&**view).is_some_and(|id| id.to_string() == "potterdeck-blur")).count()
            };
            let mut translucent = potterdeck::config::Config::default();
            translucent.window_opacity = 0.8;
            translucent.window_blur = true;
            potterdeck::config::set(translucent);
            workspace::apply_window_style(&workspace.window);
            workspace::apply_window_style(&workspace.window);
            assert!(!workspace.window.isOpaque());
            assert_eq!(blur_views(), 1, "el desenfoque no se duplica");
            assert!(!workspace::terminal_views(&root_view)[0].isOpaque());
            potterdeck::config::set(potterdeck::config::Config::default());
            workspace::apply_window_style(&workspace.window);
            assert!(workspace.window.isOpaque());
            assert_eq!(blur_views(), 0);
            assert!(workspace::terminal_views(&root_view)[0].isOpaque());
        }
        workspace.window.orderOut(None);
        println!(
            "AppKit: cuatro splits, portapapeles, redimensionado, cierre de paneles y renombrado verificados."
        );
    });
}

fn click_panel(workspace: &workspace::Workspace, pane: &terminal_view::TerminalView) {
    let origin = pane.convertPoint_toView(NSPoint::new(20.0, 20.0), None);
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::LeftMouseDown, origin, NSEventModifierFlags::empty(), 0.0,
        workspace.window.windowNumber(), None, 0, 1, 1.0,
    ).unwrap();
    pane.mouseDown(&event);
}

fn assert_exclusive_focus(
    workspace: &workspace::Workspace,
    panels: &[objc2::rc::Retained<terminal_view::TerminalView>],
    expected: &terminal_view::TerminalView,
) {
    assert!(has_focus(workspace, expected));
    for pane in panels {
        let highlighted = std::ptr::eq(&**pane, expected);
        assert_eq!(
            pane.session().unwrap().terminal.lock().is_focused,
            highlighted
        );
        let bounds = pane.bounds();
        let image = pane.bitmapImageRepForCachingDisplayInRect(bounds).unwrap();
        pane.cacheDisplayInRect_toBitmapImageRep(bounds, &image);
        let edge = image.colorAtX_y(1, image.pixelsHigh() / 2).unwrap();
        assert_eq!(
            edge.blueComponent() > 0.5,
            highlighted,
            "panel {}",
            pane.session().unwrap().pid
        );
    }
}

fn drag_divider(workspace: &workspace::Workspace, row: &NSSplitView, to_x: f64) {
    let first = row.arrangedSubviews().objectAtIndex(0).frame();
    let x = first.origin.x + first.size.width + row.dividerThickness() / 2.0;
    let y = row.bounds().size.height / 2.0;
    let event = |kind, x| {
        let point = row.convertPoint_toView(NSPoint::new(x, y), None);
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, point, NSEventModifierFlags::empty(), 0.0, workspace.window.windowNumber(),
            None, 0, 1, 1.0,
        ).unwrap()
    };
    workspace
        .app
        .postEvent_atStart(&event(NSEventType::LeftMouseUp, to_x), true);
    workspace
        .app
        .postEvent_atStart(&event(NSEventType::LeftMouseDragged, to_x), true);
    row.mouseDown(&event(NSEventType::LeftMouseDown, x));
}

fn has_focus(workspace: &workspace::Workspace, pane: &terminal_view::TerminalView) -> bool {
    workspace.window.firstResponder().is_some_and(|responder| {
        let expected: &objc2_app_kit::NSResponder = pane;
        std::ptr::eq(&*responder, expected)
    })
}

fn wait_for<T>(mut poll: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(result) = poll() {
            return result;
        }
        assert!(Instant::now() < deadline, "timed out waiting for PTY");
        thread::sleep(Duration::from_millis(15));
    }
}

fn locate_marker(session: &potterdeck::session::Session, marker: &str) -> Point<usize> {
    wait_for(|| {
        let term = session.terminal.lock();
        let content = term.renderable_content();
        let offset = content.display_offset;
        let mut last_line = None;
        let mut line = String::new();
        let mut first_point = None;
        for entry in content.display_iter {
            if last_line != Some(entry.point.line) {
                last_line = Some(entry.point.line);
                first_point = point_to_viewport(offset, entry.point);
                line.clear();
            }
            line.push(entry.cell.c);
            if line == marker {
                return first_point;
            }
        }
        None
    })
}
