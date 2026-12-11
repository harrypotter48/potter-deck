//! Fresh integration smoke with temporary projects and a private app configuration.
use std::fs;
use std::time::{Duration, Instant};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::TermMode;
use objc2::rc::Retained;
use objc2_app_kit::NSView;
use objc2_foundation::{NSDate, NSRect, NSRunLoop};
use potterdeck::session::Session;

use super::{has_focus, wait_for};
use crate::ide;
use crate::terminal_view::TerminalView;
use crate::workspace::{self, Workspace};

pub(super) fn verify(
    workspace: &Workspace,
    root: &NSView,
    origin: &TerminalView,
    panes: &[Retained<TerminalView>],
) {
    let original = layout(root);
    let shell = origin.session().unwrap();
    let folder = shell.directory.join("sub dir");
    fs::create_dir(&folder).unwrap();
    let first = folder.join("finder-ts.ts");
    let second = folder.join("mbv2-check.yaml");
    let text: String = (1..=80)
        .map(|line| format!("const line{line} = {line};\n"))
        .collect();
    fs::write(&first, &text).unwrap();
    fs::write(&second, "project: mbv2\n").unwrap();
    fs::write(folder.join("finder-json.json"), "{\"project\": \"mbv2\"}\n").unwrap();

    // 002-term-open: RF-1.H1, RF-1.E1, RF-3.H1, RF-3.E1.
    assert!(shell.write(b"cd 'sub dir'; alohamora .; print $? > spell-result\r".to_vec()));
    let editor = fetch_editor(root, origin);
    let session = editor.session().unwrap();
    if std::env::var_os("POTTERDECK_TEST_DOWNLOAD").is_some() {
        let cache = std::path::PathBuf::from(std::env::var_os("XDG_CACHE_HOME").unwrap());
        let executable = cache
            .join("PotterDeck/Fresh/0.5.11")
            .join(format!("{}-apple-darwin", std::env::consts::ARCH))
            .join("fresh");
        let version = std::process::Command::new(executable)
            .arg("--version")
            .output()
            .unwrap();
        assert!(version.status.success());
        assert_eq!(
            String::from_utf8(version.stdout).unwrap().trim(),
            "fresh 0.5.11"
        );
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    while !on_right(session, "mbv2-check.yaml") {
        assert!(
            Instant::now() < deadline,
            "Fresh no mostró el explorador esperado:\n{}",
            rows(&session.terminal.lock(), 0).join("\n")
        );
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.015));
    }
    assert_eq!(workspace::terminal_views(root).len(), 1);
    assert!(has_focus(workspace, &editor));
    assert_ne!(session.pid, shell.pid);
    wait_for(|| {
        fs::read_to_string(folder.join("spell-result"))
            .ok()
            .filter(|result| result.trim() == "0")
    });

    let background = panes
        .iter()
        .find(|pane| pane.id() != origin.id())
        .unwrap()
        .session()
        .unwrap();
    assert!(background.write(b"printf 'still alive' > ide-background\r".to_vec()));
    wait_for(|| fs::read_to_string(background.directory.join("ide-background")).ok());

    quick_open(session, "finder-ts.ts", "const line1 = 1;");
    assert!(session.write(b"// retained ".to_vec()));
    quick_open(session, "mbv2-check.yaml", "project: mbv2");
    assert_eq!(
        workspace::terminal_views(root)[0].session().unwrap().pid,
        session.pid
    );
    assert!(!fs::read_to_string(&first).unwrap().contains("// retained "));
    quick_open(session, "finder-ts.ts", "// retained ");
    assert!(session.write(vec![19])); // Ctrl+S
    wait_native(|| fs::read_to_string(&first).is_ok_and(|text| text.contains("// retained ")));
    quit(session, workspace, root, origin, &original);

    // RF-2.H1: verify the actual saved file, rather than inferring the cursor location from argv.
    fs::write(&first, &text).unwrap();
    assert!(shell.write(b"term open finder-ts.ts:42; print $? > file-result\r".to_vec()));
    let direct = fetch_editor(root, origin);
    let session = direct.session().unwrap();
    wait_native(|| anywhere(session, "const line42 = 42;"));
    assert!(session.write(b"// line 42 ".to_vec()));
    assert!(session.write(vec![19]));
    wait_native(|| {
        fs::read_to_string(&first)
            .is_ok_and(|text| text.lines().nth(41) == Some("// line 42 const line42 = 42;"))
    });
    quit(session, workspace, root, origin, &original);

    // RF-4.H1: the error is returned by the zsh command while all four panels remain visible.
    assert!(
        shell.write(b"term open missing.ts:42 >/dev/null 2>&1; print $? > open-error\r".to_vec())
    );
    wait_for(|| {
        fs::read_to_string(folder.join("open-error"))
            .ok()
            .filter(|result| result.trim() == "1")
    });
    assert_eq!(layout(root), original);

    assert!(shell.write(b"cd ..; print restored > 'sub dir/original-cwd'\r".to_vec()));
    wait_for(|| fs::read_to_string(folder.join("original-cwd")).ok());
    println!(
        "AppKit: Fresh muestra el sidebar derecho, abre varios archivos en un proceso y restaura los cuatro shells."
    );
}

fn layout(root: &NSView) -> Vec<(u32, NSRect)> {
    workspace::terminal_views(root)
        .iter()
        .map(|pane| {
            (
                pane.session().unwrap().pid,
                pane.convertRect_toView(pane.bounds(), None),
            )
        })
        .collect()
}

fn fetch_editor(root: &NSView, origin: &TerminalView) -> Retained<TerminalView> {
    wait_native(|| {
        workspace::terminal_views(root).first().is_some_and(|pane| {
            pane.id() != origin.id()
                && pane.session().is_some_and(|session| {
                    session
                        .terminal
                        .lock()
                        .mode()
                        .contains(TermMode::ALT_SCREEN)
                })
        })
    });
    workspace::terminal_views(root).remove(0)
}

fn quick_open(editor: &Session, name: &str, file_content: &str) {
    let occurrences = || {
        rows(&editor.terminal.lock(), 0)
            .iter()
            .map(|row| row.matches(name).count())
            .sum::<usize>()
    };
    let initial = occurrences();
    assert!(editor.write([&[16], name.as_bytes()].concat())); // Ctrl+P, then the query.
    wait_for_screen(editor, || occurrences() >= initial + 2);
    assert!(editor.write(b"\r".to_vec()));
    wait_for_screen(editor, || anywhere(editor, file_content));
}

#[track_caller]
fn wait_for_screen(session: &Session, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "Fresh no mostró el contenido esperado:\n{}",
            rows(&session.terminal.lock(), 0).join("\n")
        );
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.015));
    }
}

fn quit(
    editor: &Session,
    workspace: &Workspace,
    root: &NSView,
    origin: &TerminalView,
    original: &[(u32, NSRect)],
) {
    assert!(editor.write(vec![17])); // Ctrl+Q, stand-alone Fresh, no detached daemon.
    wait_native(|| !ide::contains(origin.id()));
    assert_eq!(layout(root), original);
    assert!(has_focus(workspace, origin));
}

fn on_right(session: &Session, label: &str) -> bool {
    let term = session.terminal.lock();
    let half = term.columns() / 2;
    rows(&term, half).iter().any(|row| row.contains(label))
}

fn anywhere(session: &Session, needle: &str) -> bool {
    rows(&session.terminal.lock(), 0)
        .iter()
        .any(|row| row.contains(needle))
}

fn rows(
    term: &alacritty_terminal::term::Term<potterdeck::session::TerminalEvents>,
    first_column: usize,
) -> Vec<String> {
    let mut rows = vec![String::new(); term.screen_lines()];
    let content = term.renderable_content();
    for cell in content.display_iter {
        if cell.point.column.0 >= first_column
            && let Some(point) =
                alacritty_terminal::term::point_to_viewport(content.display_offset, cell.point)
            && let Some(row) = rows.get_mut(point.line)
        {
            row.push(cell.cell.c);
        }
    }
    rows
}

#[track_caller]
fn wait_native(mut ready: impl FnMut() -> bool) {
    let timeout = if std::env::var_os("POTTERDECK_TEST_DOWNLOAD").is_some() {
        95
    } else {
        12
    };
    let deadline = Instant::now() + Duration::from_secs(timeout);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "Agotado el tiempo de espera de Fresh en AppKit."
        );
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.015));
    }
}
