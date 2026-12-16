// Acceptance scenarios for 001-mbv2-splits using four real zsh PTYs.
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use alacritty_terminal::term::TermMode;
use potterdeck::session::{Session, Size, paste_bytes};

const SIZE: Size = Size {
    columns: 100,
    rows: 24,
    cell_width: 8,
    cell_height: 16,
};

fn wait_for(mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(8);
    while !ready() {
        assert!(Instant::now() < end, "timed out waiting for zsh");
        thread::sleep(Duration::from_millis(15));
    }
}

fn saw_file(path: &Path, expected: &str) -> bool {
    fs::read_to_string(path).is_ok_and(|value| value.trim() == expected)
}

#[test]
fn four_zsh_sessions_have_isolated_processes_directories_and_startup_files() {
    // RF-1.H1, RF-1.E1, RF-1.F1, RF-1.S1, RF-3.F1, RF-3.S1
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join(".zshrc"),
        "PROMPT='> '\nalias deckprobe='print loaded'\n",
    )
    .unwrap();
    let dirs: Vec<_> = (0..4)
        .map(|i| {
            let path = root.path().join(format!("repo-{i}"));
            fs::create_dir(&path).unwrap();
            path.canonicalize().unwrap()
        })
        .collect();
    let panes: Vec<_> = dirs
        .iter()
        .map(|dir| Session::spawn(dir, SIZE, Some(root.path()), || {}).unwrap())
        .collect();
    let pids: HashSet<_> = panes.iter().map(|pane| pane.pid).collect();
    assert_eq!(pids.len(), 4);
    for (pane, dir) in panes.iter().zip(&dirs) {
        assert!(
            pane.write(
                b"deckprobe > startup; print -r -- \"$PWD\" > location; print -r -- \"$$\" > pid\r"
                    .to_vec()
            )
        );
        wait_for(|| saw_file(&dir.join("startup"), "loaded"));
        wait_for(|| saw_file(&dir.join("location"), dir.to_str().unwrap()));
        wait_for(|| saw_file(&dir.join("pid"), &pane.pid.to_string()));
    }
    assert!(panes[0].write(b"cd ..; print -r -- focused > changed\r".to_vec()));
    wait_for(|| saw_file(&root.path().join("changed"), "focused"));
    assert!(dirs.iter().all(|dir| !dir.join("changed").exists()));

    let dimensions = Size {
        columns: 55,
        rows: 12,
        ..SIZE
    };
    panes[2].resize(dimensions);
    assert!(panes[2].write(b"stty size > size\r".to_vec()));
    wait_for(|| saw_file(&dirs[2].join("size"), "12 55"));
    assert!(panes[3].write(b"stty size > size\r".to_vec()));
    wait_for(|| saw_file(&dirs[3].join("size"), "24 100"));

    assert!(Session::spawn(&root.path().join("missing"), SIZE, Some(root.path()), || {}).is_err());
    assert!(panes[0].write(b"exit\r".to_vec()));
    wait_for(|| !panes[0].alive());
    assert!(!panes[0].write(b"unexpected".to_vec()));
    assert!(panes[1..].iter().all(Session::alive));
}

#[test]
fn interrupt_is_delivered_to_only_the_target_foreground_session() {
    // RF-3.E1
    let dir = tempfile::tempdir().unwrap();
    let pane = Session::spawn(dir.path(), SIZE, Some(dir.path()), || {}).unwrap();
    pane.write(b"while true; do print running > active; sleep 1; done\r".to_vec());
    wait_for(|| saw_file(&dir.path().join("active"), "running"));
    pane.write(vec![3]);
    wait_for(|| {
        pane.write(b"print stopped > stopped\r".to_vec());
        thread::sleep(Duration::from_millis(25));
        saw_file(&dir.path().join("stopped"), "stopped")
    });
    assert!(pane.alive());
}

#[test]
fn paste_encodes_unicode_newlines_and_empty_input() {
    // RF-4.E1, RF-4.F1
    let text = "áéí · 🪄\nsegunda";
    assert_eq!(
        paste_bytes(text, TermMode::BRACKETED_PASTE),
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    );
    assert_eq!(
        paste_bytes("uno\r\ndos\ntres", TermMode::empty()),
        b"uno\rdos\rtres"
    );
    assert!(paste_bytes("", TermMode::BRACKETED_PASTE).is_empty());
    assert_eq!(
        paste_bytes("a\x1b[201~b", TermMode::BRACKETED_PASTE),
        b"\x1b[200~a[201~b\x1b[201~"
    );
}

#[test]
fn shell_clipboard_requests_do_not_forward_clipboard_data() {
    // RF-4.S1: issue a clipboard query from a child and inspect its own PTY.
    let dir = tempfile::tempdir().unwrap();
    let pane = Session::spawn(dir.path(), SIZE, Some(dir.path()), || {}).unwrap();
    assert!(pane.write(b"printf '\\033]52;c;?\\007'; stty -echo; read -t 0.3 -k 1 reply; print -r -- \"<$reply>\" > probe; stty echo\r".to_vec()));
    wait_for(|| saw_file(&dir.path().join("probe"), "<>"));
}

#[test]
fn a_fresh_shell_never_reports_the_launcher_directory() {
    // The child may still sit in the app's directory right after fork; the live directory must not show it.
    let target = tempfile::tempdir().unwrap();
    let target = target.path().canonicalize().unwrap();
    let mut wrong = 0;
    for _ in 0..40 {
        let session = Session::spawn(&target, SIZE, None, || {}).unwrap();
        if session.current_directory() != target {
            wrong += 1;
        }
    }
    assert_eq!(wrong, 0, "fresh shells reported another directory");
}

#[test]
fn kitty_modes_follow_the_program_and_return_the_keyboard_to_the_shell() {
    // 008 RF-1, RF-2, INV-3
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join(".zshrc"), "PROMPT='> '\n").unwrap();
    let pane = Session::spawn(root.path(), SIZE, Some(root.path()), || {}).unwrap();
    let mode = || *pane.terminal.lock().mode();
    assert!(!mode().contains(TermMode::DISAMBIGUATE_ESC_CODES));

    // A program holding the foreground keeps its modes.
    assert!(pane.write(b"printf '\\e[>1u'; sleep 3\r".to_vec()));
    wait_for(|| mode().contains(TermMode::DISAMBIGUATE_ESC_CODES));
    thread::sleep(Duration::from_millis(300));
    pane.reset_keyboard_if_shell_foreground();
    assert!(mode().contains(TermMode::DISAMBIGUATE_ESC_CODES), "el programa sigue en primer plano");

    // Once it ends without popping them, the shell gets a normal keyboard back.
    wait_for(|| {
        pane.reset_keyboard_if_shell_foreground();
        !mode().contains(TermMode::DISAMBIGUATE_ESC_CODES)
    });
}

#[test]
fn zsh_reports_each_command_without_touching_the_users_files() {
    // 009 RF-1, RF-2, RF-4, RF-7, RF-8, RF-9
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    let user = tempfile::tempdir().unwrap();
    fs::write(user.path().join(".zshenv"), "export FROM_ZSHENV=uno\n").unwrap();
    fs::write(user.path().join(".zshrc"), "PROMPT='> '\nexport FROM_ZSHRC=dos\n").unwrap();
    let ours = tempfile::tempdir().unwrap();
    potterdeck::session::zsh::write_startup_files(ours.path()).unwrap();
    let env: HashMap<String, String> = [
        ("ZDOTDIR".to_owned(), ours.path().to_string_lossy().into_owned()),
        (
            potterdeck::session::zsh::USER_ZDOTDIR_ENV.to_owned(),
            user.path().to_string_lossy().into_owned(),
        ),
    ]
    .into();
    let pane =
        Session::spawn_program(user.path(), SIZE, potterdeck::session::login_shell(), env, || {})
            .unwrap();
    let finished = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&finished);
    pane.commands.on_finish(move |command| seen.lock().unwrap().push(command));

    // The user's own files load and the user gets their ZDOTDIR back.
    let dir = user.path().canonicalize().unwrap();
    assert!(pane.write(b"print -r -- \"$FROM_ZSHENV $FROM_ZSHRC $ZDOTDIR $HISTFILE\" > env\r".to_vec()));
    wait_for(|| {
        saw_file(
            &dir.join("env"),
            // The history stays the user's, not PotterDeck's directory.
            &format!("uno dos {0} {0}/.zsh_history", user.path().to_str().unwrap()),
        )
    });
    // The first prompt ends no command (RF-9); the print above did.
    wait_for(|| finished.lock().unwrap().len() == 1);
    assert_eq!(finished.lock().unwrap()[0].code, Some(0));

    // A failing command reports its text, code and duration once.
    assert!(pane.write(b"sh -c 'sleep 1; exit 3'\r".to_vec()));
    wait_for(|| finished.lock().unwrap().len() == 2);
    let last = pane.commands.last().unwrap();
    assert_eq!(last.command, "sh -c 'sleep 1; exit 3'");
    assert_eq!(last.code, Some(3));
    assert!(last.duration >= Duration::from_secs(1), "{:?}", last.duration);
    assert!(pane.commands.running().is_none());

    // While a command runs, the pane knows which.
    assert!(pane.write(b"sleep 2\r".to_vec()));
    wait_for(|| pane.commands.running().as_deref() == Some("sleep 2"));
    wait_for(|| finished.lock().unwrap().len() == 3);
    assert_eq!(finished.lock().unwrap().len(), 3);
}

#[test]
fn links_are_found_under_wrapped_text_and_osc8_but_never_for_other_schemes() {
    // 011 RF-1, RF-2, RF-4, INV-1
    use alacritty_terminal::index::{Column, Point};

    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join(".zshrc"), "PROMPT='> '\n").unwrap();
    let dir = root.path().canonicalize().unwrap();
    let pane = Session::spawn(&dir, SIZE, Some(root.path()), || {}).unwrap();
    // The typed command never holds a whole URL, so only the output can match.
    let long = format!("https://{}", "a".repeat(130));
    let script = concat!(
        "printf 'https://%s\\n' \"$(printf 'a%.0s' {1..130})\"; ",
        "printf '\\e]8;;https://osc.example/p\\e\\\\texto\\e]8;;\\e\\\\ \\e]8;;file:///etc/passwd\\e\\\\malo\\e]8;;\\e\\\\\\n'; ",
        "print done > done\r",
    );
    assert!(pane.write(script.as_bytes().to_vec()));
    wait_for(|| saw_file(&dir.join("done"), "done"));
    wait_for(|| {
        let terminal = pane.terminal.lock();
        let text: String = (0..SIZE.rows as usize)
            .flat_map(|line| (0..SIZE.columns as usize).map(move |column| (line, column)))
            .map(|(line, column)| terminal.grid()[alacritty_terminal::index::Line(line as i32)][Column(column)].c)
            .collect();
        text.contains("texto") && text.contains("malo")
    });

    let mut found = Vec::new();
    for line in 0..SIZE.rows as usize {
        for column in 0..SIZE.columns as usize {
            if let Some(link) = pane.link_at(Point::new(line, Column(column))) {
                found.push(link);
            }
        }
    }
    assert_eq!(found.iter().filter(|link| **link == long).count(), 138, "cada celda del URL partido en dos filas lo devuelve entero");
    assert_eq!(found.iter().filter(|link| *link == "https://osc.example/p").count(), 5, "las cinco celdas de «texto»");
    assert!(found.iter().all(|link| !link.starts_with("file:")), "{found:?}");
}
