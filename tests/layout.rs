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
            Tab { label: "Terminal".into(), root: pane("/tmp") },
            Tab {
                label: "mbv2 api".into(),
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
    let plain = Saved { selected: 0, tabs: vec![Tab { label: "Terminal".into(), root: pane("/tmp") }] };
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
