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
