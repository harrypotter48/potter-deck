// Acceptance scenarios for 003-config: parsing, validation and the default file.
use std::fs;

use potterdeck::config::{self, Action, Config, Shortcut};

#[test]
fn default_template_matches_defaults_without_warnings() {
    // RF-1.H1
    let (config, warnings) = config::parse(config::TEMPLATE);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(config, Config::default());
}

#[test]
fn comments_blank_lines_and_multiline_lists_are_read() {
    // RF-1.E1
    let text = "\n# nota\n[font]\nsize = 15.5 # grande\nfamily = \"Menlo # no es comentario\"\n\n[colors]\nansi = [\n  \"#000000\", \"#010101\", \"#020202\", \"#030303\", # fila\n  \"#040404\", \"#050505\", \"#060606\", \"#070707\",\n  \"#080808\", \"#090909\", \"#0a0a0a\", \"#0b0b0b\",\n  \"#0c0c0c\", \"#0d0d0d\", \"#0e0e0e\", \"#0f0f0f\",\n]\n[terminal]\nscrollback = 50000\n";
    let (config, warnings) = config::parse(text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(config.font_size, 15.5);
    assert_eq!(config.font_family.as_deref(), Some("Menlo # no es comentario"));
    assert_eq!(config.ansi[15].r, 15);
    assert_eq!(config.scrollback, 50_000);
}

#[test]
fn invalid_entries_warn_with_line_and_keep_the_rest() {
    // RF-3.F1
    let text = "[font]\nsize = 500\n[colors]\nbackground = \"rojo\"\ncursor = \"#ffffff\"\n[nada]\nx = 1\n[border]\nwidth = \"ancho\"\nmal\n";
    let (config, warnings) = config::parse(text);
    assert_eq!(config.font_size, Config::default().font_size);
    assert_eq!(config.background, Config::default().background);
    assert_eq!(config.cursor.r, 255);
    assert_eq!(warnings.len(), 5, "{warnings:?}");
    assert!(warnings[0].starts_with("línea 2:"));
    assert!(warnings.iter().any(|w| w.starts_with("línea 7:")));
    assert!(warnings.iter().any(|w| w.starts_with("línea 10:")));
}

#[test]
fn clashing_shortcuts_fall_back_to_their_defaults() {
    // RF-3.F2
    let text = "[keys]\nnew_tab = \"cmd+shift+d\"\nsplit_down = \"cmd+shift+d\"\nclose_panel = \"cmd+c\"\nsplit_right = \"cmd+opt+j\"\n";
    let (config, warnings) = config::parse(text);
    assert_eq!(config.shortcut(Action::NewTab), Action::NewTab.default_shortcut());
    assert_eq!(config.shortcut(Action::SplitDown), Action::SplitDown.default_shortcut());
    assert_eq!(config.shortcut(Action::ClosePanel), Action::ClosePanel.default_shortcut());
    let split = config.shortcut(Action::SplitRight);
    assert_eq!((split.key, split.option), ('j', true));
    assert_eq!(warnings.len(), 2, "{warnings:?}");
}

#[test]
fn an_override_that_takes_another_actions_default_is_rejected() {
    // RF-3.F2: moving next_panel onto cmd+d would shadow split_right.
    let (config, warnings) = config::parse("[keys]\nnext_panel = \"cmd+d\"\n");
    assert_eq!(config.shortcut(Action::NextPanel), Action::NextPanel.default_shortcut());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn unsafe_shells_and_shortcuts_are_rejected() {
    // RF-3.S1
    let text = "[terminal]\nshell = \"zsh\"\n[keys]\nnew_tab = \"ctrl+t\"\nclose_panel = \"w\"\n";
    let (config, warnings) = config::parse(text);
    assert_eq!(config.shell, None);
    assert_eq!(config.shell_path(), "/bin/zsh");
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    let (config, warnings) = config::parse("[terminal]\nshell = \"/bin/sh\"\n");
    assert!(warnings.is_empty());
    assert_eq!(config.shell_path(), "/bin/sh");
    assert!(Shortcut::parse("cmd+shift+]").is_ok());
    assert!(Shortcut::parse("cmd++").is_ok_and(|s| s.key == '+'));
}

#[test]
fn default_file_is_created_once_and_never_overwritten() {
    // RF-4.H1 · POTTERDECK_CONFIG is process-wide, so this is the only test that sets it.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("nested/config.toml");
    // SAFETY: no other test in this binary reads or writes the environment.
    unsafe { std::env::set_var("POTTERDECK_CONFIG", &file) };
    assert_eq!(config::ensure_default_file().unwrap(), file);
    assert_eq!(fs::read_to_string(&file).unwrap(), config::TEMPLATE);
    fs::write(&file, "[border]\nwidth = 4\n").unwrap();
    config::ensure_default_file().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "[border]\nwidth = 4\n");
    let (loaded, warnings) = config::load();
    assert!(warnings.is_empty());
    assert_eq!(loaded.border_width, 4.0);
    fs::remove_file(&file).unwrap();
    assert_eq!(config::load().0, Config::default());
}

#[test]
fn window_opacity_and_blur_are_read_and_validated() {
    // 007 RF-1, RF-3, RF-6, RF-7, INV-2
    let (config, warnings) = config::parse("[window]\nopacity = 0.8\nblur = true\n");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!((config.window_opacity, config.window_blur), (0.8, true));
    assert_eq!(Config::default().window_opacity, 1.0);
    for bad in ["opacity = 2", "opacity = 0.1", "opacity = \"x\""] {
        let (config, warnings) = config::parse(&format!("[window]\n{bad}\n[colors]\ncursor = \"#ffffff\"\n"));
        assert_eq!(warnings.len(), 1, "{bad}: {warnings:?}");
        assert_eq!(config.window_opacity, 1.0);
        assert_eq!(config.cursor.r, 255);
    }
    let (_, warnings) = config::parse("[window]\nblur = true\n");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let (_, warnings) = config::parse("[window]\nblur = \"si\"\n");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn command_marks_and_notification_threshold_are_read_and_validated() {
    let defaults = Config::default();
    assert!(defaults.command_marks);
    assert_eq!(defaults.notify_after, 10);
    let (config, warnings) = config::parse("[terminal]\ncommand_marks = false\n[notifications]\nafter = 30\n");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!config.command_marks);
    assert_eq!(config.notify_after, 30);
    let (config, warnings) = config::parse("[notifications]\nafter = 2.5\n[terminal]\ncommand_marks = 3\n");
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!((config.command_marks, config.notify_after), (true, 10));
}
