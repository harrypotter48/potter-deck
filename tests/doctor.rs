//! Spec 015 RF-1, RF-3, RF-10, RF-11, INV-1: `doctor` contra un Mac inventado.
use potterdeck::doctor::{CalendarCheck, Inputs, Level, check_tool, render, run_checks};
use potterdeck::tools::{Env, Located, TOOLS, Tool};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const MANIFEST: &str = "[tools.fresh]\npinned = \"0.5.11\"\nminimum = \"0.5.0\"\nrequires_potterdeck = \"0.2.0\"\n\n[tools.mac-cleaner]\nminimum = \"0.1.0\"\n";

fn program(dir: &Path, name: &str, output: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\necho '{output}'\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn env(root: &Path) -> Env {
    Env { home: root.join("home"), cache: root.join("cache"), path: vec![root.join("bin")] }
}

fn tool(id: &str) -> &'static Tool {
    TOOLS.iter().find(|tool| tool.id == id).unwrap()
}

fn level(root: &Path, id: &str) -> Level {
    check_tool(tool(id), &env(root), (0, 2, 0), MANIFEST).level
}

#[test]
fn a_tool_is_compared_with_the_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    assert_eq!(level(dir.path(), "fresh"), Level::Fail, "ausente");
    program(&bin, "fresh", "fresh 0.5.11");
    assert_eq!(level(dir.path(), "fresh"), Level::Ok, "la fijada");
    program(&bin, "fresh", "fresh 0.5.8");
    assert_eq!(level(dir.path(), "fresh"), Level::Warn, "más vieja que la fijada pero sobre el mínimo");
    program(&bin, "fresh", "fresh 0.4.0");
    assert_eq!(level(dir.path(), "fresh"), Level::Fail, "por debajo del mínimo");
    program(&bin, "fresh", "fresh 0.9.0");
    assert_eq!(level(dir.path(), "fresh"), Level::Warn, "más nueva que la probada");
    program(&bin, "fresh", "sin versión aquí");
    assert_eq!(level(dir.path(), "fresh"), Level::Warn, "sin versión no es rota");
}

#[test]
fn a_broken_mac_cleaner_link_is_a_failure_with_the_fix_command() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("home/.local/bin");
    fs::create_dir_all(&local).unwrap();
    std::os::unix::fs::symlink(dir.path().join("nowhere"), local.join("mac-cleaner-ui")).unwrap();
    let result = check_tool(tool("mac-cleaner"), &env(dir.path()), (0, 2, 0), MANIFEST);
    assert_eq!(result.level, Level::Fail);
    assert!(result.fix.as_deref().unwrap().contains("doctor --fix"));
}

#[test]
fn a_tool_requiring_a_newer_potterdeck_is_flagged() {
    let dir = tempfile::tempdir().unwrap();
    program(&dir.path().join("bin"), "fresh", "fresh 0.5.11");
    let result = check_tool(tool("fresh"), &env(dir.path()), (0, 1, 0), MANIFEST);
    assert_eq!(result.level, Level::Warn);
    assert!(result.detail.contains("potterdeck update"));
}

#[test]
fn a_new_registry_entry_shows_up_without_touching_doctor() {
    fn found(_: &Env) -> Located {
        Located::Missing
    }
    let extra = Tool {
        id: "extra",
        name: "Extra",
        purpose: "prueba",
        required: false,
        spell: None,
        locate: found,
        fix_hint: "instálala",
        fix: None,
        update: None,
    };
    let dir = tempfile::tempdir().unwrap();
    let result = check_tool(&extra, &env(dir.path()), (0, 2, 0), MANIFEST);
    assert_eq!(result.level, Level::Fail);
    assert!(result.title.contains("Extra"));
}

#[test]
fn the_report_counts_levels_and_doctor_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let env = env(dir.path());
    let before = fs::read_dir(dir.path()).unwrap().count();
    let inputs = Inputs { env: &env, current: "0.2.0", latest: None, config_warnings: vec![], command_marks: true, calendar: CalendarCheck::default() };
    let checks = run_checks(&inputs, MANIFEST);
    let (text, fails) = render(&checks);
    assert!(fails >= 1, "Fresh y Mac Cleaner no están");
    assert!(text.contains("→ potterdeck doctor --fix"));
    assert!(text.trim_end().ends_with(&format!("{fails} ✗")));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), before, "INV-1");
}

#[test]
fn the_embedded_manifest_pins_the_fresh_version_the_code_downloads() {
    let expect = potterdeck::tools::expectations(potterdeck::tools::MANIFEST, "fresh");
    let pinned = potterdeck::update::parse_version(potterdeck::fresh::PINNED);
    assert_eq!(expect.pinned, pinned);
}

// ---- --fix y --update (RF-5, RF-6, RF-8) ----
use potterdeck::doctor::{Action, apply_fixes, link_command};

fn repo_with_script(root: &Path, body: &str) -> PathBuf {
    let repo = root.join("improve-my-mac");
    fs::create_dir_all(repo.join("scripts")).unwrap();
    fs::write(repo.join("scripts/install-tui.sh"), format!("#!/bin/bash\n{body}\n")).unwrap();
    repo
}

fn config_with_repo(repo: &Path) -> potterdeck::config::Config {
    let text = format!("[tools.mac-cleaner]\nrepo = \"{}\"\n", repo.display());
    let (config, warnings) = potterdeck::config::parse(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    config
}

#[test]
fn the_command_link_is_created_but_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let env = env(dir.path());
    let exe = dir.path().join("PotterDeck.app/Contents/MacOS/potterdeck");
    link_command(&env, &exe).unwrap();
    assert_eq!(fs::read_link(env.local_bin().join("potterdeck")).unwrap(), exe);
    assert!(link_command(&env, &exe).unwrap_err().contains("ya existe"));
}

#[test]
fn fix_rebuilds_mac_cleaner_from_the_configured_repo_and_a_failure_does_not_stop_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let env = env(dir.path());
    let repo = repo_with_script(
        dir.path(),
        "mkdir -p \"$HOME/.local/bin\"; printf '#!/bin/sh\\necho 0.1.0\\n' > \"$HOME/.local/bin/mac-cleaner-ui\"; chmod +x \"$HOME/.local/bin/mac-cleaner-ui\"",
    );
    let missing = check_tool(tool("mac-cleaner"), &env, (0, 2, 0), MANIFEST);
    assert_eq!(missing.action, Some(Action::Tool("mac-cleaner")));
    let link = potterdeck::doctor::Check {
        action: Some(Action::LinkCommand),
        level: Level::Warn,
        title: "Comando potterdeck".into(),
        detail: String::new(),
        fix: None,
    };
    let exe = dir.path().join("potterdeck");

    // Sin `repo`: falla, pero el enlace igualmente se crea.
    let checks = vec![check_tool(tool("mac-cleaner"), &env, (0, 2, 0), MANIFEST), link];
    let done = apply_fixes(&checks, &env, &potterdeck::config::Config::default(), &exe);
    assert!(done[0].result.as_ref().unwrap_err().contains("[tools.mac-cleaner] repo"));
    assert!(done[1].result.is_ok());

    // Con `repo`: el script deja el enlace y `doctor` lo ve bien.
    let done = apply_fixes(&checks[..1], &env, &config_with_repo(&repo), &exe);
    assert!(done[0].result.is_ok(), "{:?}", done[0].result);
    assert_eq!(level(dir.path(), "mac-cleaner"), Level::Ok);
}

#[test]
fn a_failing_rebuild_script_reports_why() {
    let dir = tempfile::tempdir().unwrap();
    let env = env(dir.path());
    let repo = repo_with_script(dir.path(), "echo boom >&2; exit 3");
    let checks = vec![check_tool(tool("mac-cleaner"), &env, (0, 2, 0), MANIFEST)];
    let done = apply_fixes(&checks, &env, &config_with_repo(&repo), &dir.path().join("x"));
    assert!(done[0].result.as_ref().unwrap_err().contains("boom"));
}

#[test]
fn a_relative_repo_is_rejected_and_a_stale_fresh_is_ignored() {
    let (_, warnings) = potterdeck::config::parse("[tools.mac-cleaner]\nrepo = \"relativo\"\n");
    assert!(warnings.iter().any(|warning| warning.contains("ruta absoluta")));
    let dir = tempfile::tempdir().unwrap();
    let old = program(dir.path(), "fresh", "fresh 0.4.0");
    assert!(!potterdeck::tools::meets_minimum("fresh", &old));
    let good = program(dir.path(), "fresh2", "fresh 0.5.11");
    assert!(potterdeck::tools::meets_minimum("fresh", &good));
}
