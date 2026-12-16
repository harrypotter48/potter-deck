// Acceptance scenarios for 005-control: command wire format and geometry.
use potterdeck::term::{Command, Direction, Focus, Space, neighbor};

#[test]
fn commands_round_trip_and_reject_garbage() {
    use Direction::*;
    for command in [
        Command::Split(Right),
        Command::Split(Left),
        Command::Split(Up),
        Command::Split(Down),
        Command::Close,
        Command::NewTab,
        Command::Focus(Focus::Next),
        Command::Focus(Focus::Previous),
        Command::Focus(Focus::Toward(Down)),
        Command::Space(Space::Save(None)),
        Command::Space(Space::Save(Some("mbv2".into()))),
        Command::Space(Space::Open("synapse".into())),
        Command::Space(Space::Close(None)),
        Command::Space(Space::Close(Some("rigor-kit".into()))),
    ] {
        assert_eq!(Command::decode(&command.encode()), Some(command));
    }
    for text in ["", "split", "split sideways", "split right now", "close now", "focus", "tab new", "Split right", "space", "space open", "space open ../x", "space save a/b", "space close a b", "space forget x", "space save save"] {
        assert_eq!(Command::decode(text), None, "{text:?}");
    }
}

#[test]
fn direction_accepts_english_and_spanish() {
    // RF-2
    assert_eq!(Direction::parse("izquierda"), Some(Direction::Left));
    assert_eq!(Direction::parse("up"), Some(Direction::Up));
    assert_eq!(Direction::parse("arriba "), None);
    assert_eq!(Direction::parse("north"), None);
}

#[test]
fn neighbour_follows_screen_geometry_in_a_2x2_grid() {
    // Window coordinates, y grows upwards: 0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right.
    let frames = [
        [0.0, 100.0, 100.0, 100.0],
        [100.0, 100.0, 100.0, 100.0],
        [0.0, 0.0, 100.0, 100.0],
        [100.0, 0.0, 100.0, 100.0],
    ];
    assert_eq!(neighbor(&frames, 0, Direction::Right), Some(1));
    assert_eq!(neighbor(&frames, 0, Direction::Down), Some(2));
    assert_eq!(neighbor(&frames, 3, Direction::Left), Some(2));
    assert_eq!(neighbor(&frames, 3, Direction::Up), Some(1));
    // RF-5: edges have no neighbour.
    assert_eq!(neighbor(&frames, 0, Direction::Left), None);
    assert_eq!(neighbor(&frames, 0, Direction::Up), None);
    assert_eq!(neighbor(&frames, 3, Direction::Right), None);
    assert_eq!(neighbor(&frames, 3, Direction::Down), None);
}

#[test]
fn neighbour_picks_the_overlapping_and_closest_panel() {
    // A tall panel on the left and two stacked on the right; from the bottom-right one, left is the tall one.
    let frames = [
        [0.0, 0.0, 100.0, 200.0],
        [100.0, 100.0, 100.0, 100.0],
        [100.0, 0.0, 100.0, 100.0],
    ];
    assert_eq!(neighbor(&frames, 2, Direction::Left), Some(0));
    assert!(matches!(neighbor(&frames, 0, Direction::Right), Some(1 | 2)));
}

#[test]
fn colovaria_lists_sets_and_removes_the_theme_in_the_file() {
    // 012 RF-7
    use std::os::unix::fs::symlink;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let spell = dir.path().join("colovaria");
    symlink(env!("CARGO_BIN_EXE_potterdeck"), &spell).unwrap();
    let config = dir.path().join("config.toml");
    let run = |args: &[&str]| {
        let output = Command::new(&spell).args(args).env("POTTERDECK_CONFIG", &config).output().unwrap();
        (output.status.success(), String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).into_owned())
    };
    let (ok, listing, _) = run(&[]);
    assert!(ok && listing.contains("gryffindor") && listing.contains("patronus") && !listing.contains('●'), "{listing}");
    assert!(run(&["azkaban"]).0);
    assert!(std::fs::read_to_string(&config).unwrap().contains("name = \"azkaban\""));
    assert!(run(&[]).1.contains("● azkaban"));
    let (ok, _, error) = run(&["durmstrang"]);
    assert!(!ok && error.contains("durmstrang") && error.contains("slytherin"), "{error}");
    assert!(run(&["off"]).0);
    assert!(!std::fs::read_to_string(&config).unwrap().lines().any(|line| line.starts_with("name")));
}

#[test]
fn scourgify_runs_mac_cleaner_ui_from_the_path_and_explains_when_it_is_missing() {
    // 013 RF-1, RF-2
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let spell = dir.path().join("scourgify");
    symlink(env!("CARGO_BIN_EXE_potterdeck"), &spell).unwrap();
    let home = tempfile::tempdir().unwrap();
    let missing = Command::new(&spell).env("PATH", dir.path()).env("HOME", home.path()).output().unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("mac-cleaner-ui"));

    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let fake = bin.join("mac-cleaner-ui");
    std::fs::write(&fake, "#!/bin/sh\necho \"ui:$*\"\nexit 3\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = Command::new(&spell).args(["--dry"]).env("PATH", &bin).env("HOME", home.path()).output().unwrap();
    assert!(String::from_utf8_lossy(&run.stdout).contains("ui:--dry"), "{run:?}");
    assert_eq!(run.status.code(), Some(3), "el código de salida de la interfaz es el del hechizo");
}
