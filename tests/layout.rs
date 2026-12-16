// Acceptance scenarios for 004-restore: text format and live directory.
use std::path::PathBuf;

use potterdeck::layout::{Node, Saved, Tab};
use potterdeck::session::process_directory;

fn pane(path: &str) -> Node {
    Node::Pane(PathBuf::from(path))
}

fn sample() -> Saved {
    Saved {
        selected: 1,
        tabs: vec![
            Tab { label: "Terminal".into(), space: None, root: pane("/tmp") },
            Tab {
                label: "mbv2 api".into(),
                space: Some("mbv2".into()),
                root: Node::Split {
                    vertical: true,
                    ratio: 500,
                    first: Box::new(pane("/Users/x/con espacios")),
                    second: Box::new(Node::Split {
                        vertical: false,
                        ratio: 350,
                        first: Box::new(pane("/a")),
                        second: Box::new(pane("/b")),
                    }),
                },
            },
        ],
    }
}

#[test]
fn text_round_trip_keeps_tabs_splits_and_paths() {
    // RF-1.H1
    let saved = sample();
    assert_eq!(Saved::parse(&saved.to_text()), Some(saved));
}

#[test]
fn broken_files_are_rejected_not_guessed() {
    // RF-4.F1
    let good = sample().to_text();
    let truncated = good.lines().take(6).collect::<Vec<_>>().join("\n");
    for text in [
        "",
        "otra cosa\n",
        &good.replace("potterdeck-layout 1", "potterdeck-layout 2"),
        &truncated,
        &good.replace("v 500", "v 0"),
        &good.replace("v 500", "v 1000"),
        &good.replace("selected 1", "selected 9"),
        &good.replace("p /tmp", "p relativa"),
        "potterdeck-layout 1\nselected 0\n",
    ] {
        assert_eq!(Saved::parse(text), None, "{text:?}");
    }
}

#[test]
fn single_plain_tab_is_not_worth_restoring() {
    let plain = Saved { selected: 0, tabs: vec![Tab { label: "Terminal".into(), space: None, root: pane("/tmp") }] };
    assert!(!plain.is_worth_restoring());
    assert!(sample().is_worth_restoring());
}

#[test]
fn own_process_directory_matches_current_dir() {
    // RF-6.H1
    let expected = std::env::current_dir().unwrap().canonicalize().unwrap();
    let found = process_directory(std::process::id()).expect("proc_pidinfo");
    assert_eq!(found.canonicalize().unwrap(), expected);
}

#[test]
fn old_files_without_space_lines_still_read_and_bad_marks_are_rejected() {
    // RF-14.H1
    let old = "potterdeck-layout 1\nselected 0\ntab Uno\np /tmp\n";
    assert_eq!(Saved::parse(old).unwrap().tabs[0].space, None);
    assert_eq!(
        Saved::parse("potterdeck-layout 1\nselected 0\ntab Uno\nspace mbv2\np /tmp\n").unwrap().tabs[0].space.as_deref(),
        Some("mbv2")
    );
    assert_eq!(Saved::parse("potterdeck-layout 1\nselected 0\ntab Uno\nspace ../x\np /tmp\n"), None);
}

#[test]
fn space_names_cannot_escape_or_clash_with_subcommands() {
    // RF-8.S1
    use potterdeck::layout::valid_space_name;
    for bad in ["", "..", ".", "../x", "a/b", "a b", "save", "list", "close", "forget", &"x".repeat(41)] {
        assert!(!valid_space_name(bad), "{bad:?}");
    }
    for good in ["mbv2", "synapse", "rigor-kit", "a_1", &"x".repeat(40)] {
        assert!(valid_space_name(good), "{good:?}");
    }
}

#[test]
fn spaces_save_load_list_and_forget() {
    // RF-6.H1, RF-9.F1: a lone test, because it points the layout path at a temporary folder.
    let directory = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("POTTERDECK_LAYOUT", directory.path().join("layout.txt")) };
    let tab = sample().tabs.remove(1);
    assert_eq!(potterdeck::layout::save_space("mbv2", &tab), Ok(false));
    assert_eq!(potterdeck::layout::save_space("mbv2", &tab), Ok(true));
    assert_eq!(potterdeck::layout::save_space("synapse", &tab), Ok(false));
    assert_eq!(potterdeck::layout::list_spaces(), ["mbv2", "synapse"]);
    assert_eq!(potterdeck::layout::load_space("synapse").unwrap().root, tab.root);
    assert_eq!(potterdeck::layout::load_space("synapse").unwrap().space.as_deref(), Some("synapse"));
    assert!(potterdeck::layout::load_space("nada").is_err());
    assert!(potterdeck::layout::save_space("../fuga", &tab).is_err());
    assert!(!directory.path().join("fuga.txt").exists());
    std::fs::write(directory.path().join("workspaces/roto.txt"), "basura").unwrap();
    assert!(potterdeck::layout::load_space("roto").unwrap_err().contains("dañado"));
    potterdeck::layout::forget_space("mbv2").unwrap();
    assert_eq!(potterdeck::layout::list_spaces(), ["roto", "synapse"]);
    assert!(potterdeck::layout::forget_space("mbv2").is_err());
    unsafe { std::env::remove_var("POTTERDECK_LAYOUT") };
}
