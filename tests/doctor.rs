//! Spec 015 RF-1, RF-3, RF-10, RF-11, INV-1: `doctor` contra un Mac inventado.
use potterdeck::doctor::{Inputs, Level, check_tool, render, run_checks};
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
    let inputs = Inputs { env: &env, current: "0.2.0", latest: None, config_warnings: vec![], command_marks: true };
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
