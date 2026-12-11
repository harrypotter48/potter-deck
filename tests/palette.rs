// Matching rules of the command palette and its shortcuts (spec 006).
use potterdeck::config::{self, Action, Shortcut};
use potterdeck::palette::{filter, normalize, score};

const TITLES: [&str; 6] = [
    "Nueva pestaña",
    "Dividir a la derecha",
    "Dividir hacia abajo",
    "Cerrar panel",
    "Ir a: mbv2",
    "Abrir espacio: synapse",
];

#[test]
fn an_empty_query_lists_everything_in_order() {
    // RF-8
    assert_eq!(filter(&TITLES, ""), vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(filter(&TITLES, "   "), vec![0, 1, 2, 3, 4, 5]);
}

#[test]
fn letters_must_appear_in_order_ignoring_case_and_accents() {
    // RF-8
    assert_eq!(filter(&TITLES, "PESTANA"), vec![0]);
    assert_eq!(filter(&TITLES, "pestaña"), vec![0]);
    assert!(filter(&TITLES, "zzz").is_empty());
    assert_eq!(score("ab", "ba"), None, "out of order does not match");
    assert_eq!(normalize("ÁÉÍÓÚÜ"), "aeiouu");
}

#[test]
fn contiguous_and_word_start_matches_come_first() {
    // RF-8
    assert_eq!(filter(&TITLES, "der")[0], 1);
    assert_eq!(filter(&TITLES, "div")[..2], [1, 2]);
    assert_eq!(filter(&TITLES, "syn"), vec![5]);
}

#[test]
fn palette_and_tab_numbers_in_the_configuration() {
    // RF-5, RF-13
    let default = Action::Palette.default_shortcut();
    assert_eq!((default.key, default.shift), ('p', true));
    assert_eq!(default.symbols(), "⇧⌘P");
    assert_eq!(Action::SplitRight.default_shortcut().symbols(), "⌘D");
    let (config, warnings) = config::parse("[keys]\npalette = \"cmd+opt+k\"\n");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(config.shortcut(Action::Palette).key, 'k');
    // ⌘1..⌘9 select tabs and cannot be taken.
    let (config, warnings) = config::parse("[keys]\nnew_tab = \"cmd+3\"\n");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(config.shortcut(Action::NewTab), Action::NewTab.default_shortcut());
    assert!(Shortcut::parse("cmd+9").unwrap().is_tab_number());
    assert!(!Shortcut::parse("cmd+shift+9").unwrap().is_tab_number());
    assert!(!Shortcut::parse("cmd+0").unwrap().is_tab_number());
    // A palette entry that collides with another action falls back.
    let (config, warnings) = config::parse("[keys]\npalette = \"cmd+d\"\n");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(config.shortcut(Action::Palette), default);
}
