//! Spec 014 RF-5 a RF-9, contra una release falsa en disco (sin red).
use potterdeck::update::{Check, Source, install, parse_version, rollback};
use std::fs;
use std::path::Path;
use std::process::Command;

const NAME: &str = "PotterDeck-9.9.9-aarch64-apple-darwin.zip";

/// Crea `<dir>/latest.json` y `<dir>/dl/v9.9.9/{zip,sha256}`; la app falsa dice `says`.
fn release(dir: &Path, says: &str, good_sha: bool) -> Source {
    let app = dir.join("build/PotterDeck.app/Contents/MacOS");
    fs::create_dir_all(&app).unwrap();
    let bin = app.join("potterdeck");
    fs::write(&bin, format!("#!/bin/sh\necho 'potterdeck {says}'\n")).unwrap();
    Command::new("chmod").arg("755").arg(&bin).status().unwrap();
    let out = dir.join("dl/v9.9.9");
    fs::create_dir_all(&out).unwrap();
    let zip = out.join(NAME);
    Command::new("/usr/bin/ditto")
        .args(["-c", "-k", "--keepParent"])
        .arg(dir.join("build/PotterDeck.app"))
        .arg(&zip)
        .status()
        .unwrap();
    let sum = if good_sha {
        let o = Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(&zip).output().unwrap();
        String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap().to_string()
    } else {
        "0".repeat(64)
    };
    fs::write(out.join(format!("{NAME}.sha256")), format!("{sum}  {NAME}\n")).unwrap();
    fs::write(dir.join("latest.json"), r#"{"tag_name": "v9.9.9", "name": "x"}"#).unwrap();
    Source {
        latest: format!("file://{}/latest.json", dir.display()),
        downloads: format!("file://{}/dl", dir.display()),
        proto: "=file",
    }
}

fn installed(dir: &Path, says: &str) -> std::path::PathBuf {
    let app = dir.join("apps/PotterDeck.app");
    let bin = app.join("Contents/MacOS");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("potterdeck"), format!("#!/bin/sh\necho 'potterdeck {says}'\n")).unwrap();
    app
}

fn says(app: &Path) -> String {
    let out = Command::new("/bin/sh").arg(app.join("Contents/MacOS/potterdeck")).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn versions_compare_semantically() {
    assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
    assert!(parse_version("0.10.0") > parse_version("0.9.9"));
    assert_eq!(parse_version("1.2"), None);
    assert_eq!(parse_version("1.2.3-beta"), None);
}

#[test]
fn check_reports_newer_and_up_to_date_without_downloading() {
    let dir = tempfile::tempdir().unwrap();
    let source = release(dir.path(), "9.9.9", true);
    assert_eq!(potterdeck::update::check(&source, "0.1.0").unwrap(), Check::Newer("9.9.9".into()));
    assert_eq!(potterdeck::update::check(&source, "9.9.9").unwrap(), Check::UpToDate);
}

#[test]
fn an_invalid_answer_fails_clearly_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let source = release(dir.path(), "9.9.9", true);
    fs::write(dir.path().join("latest.json"), "{}").unwrap();
    let app = installed(dir.path(), "0.1.0");
    assert!(install(&source, "0.1.0", &app).unwrap_err().contains("versión válida"));
    assert_eq!(says(&app), "potterdeck 0.1.0");
}

#[test]
fn update_installs_keeps_the_previous_and_rollback_swaps() {
    let dir = tempfile::tempdir().unwrap();
    let source = release(dir.path(), "9.9.9", true);
    let app = installed(dir.path(), "0.1.0");
    // La verificación ejecuta el binario con `--version`; el script falso lo ignora y siempre responde.
    assert_eq!(install(&source, "0.1.0", &app).unwrap(), Check::Newer("9.9.9".into()));
    assert_eq!(says(&app), "potterdeck 9.9.9");
    assert_eq!(says(&dir.path().join("apps/PotterDeck.app.previous")), "potterdeck 0.1.0");
    rollback(&app).unwrap();
    assert_eq!(says(&app), "potterdeck 0.1.0");
    rollback(&app).unwrap();
    assert_eq!(says(&app), "potterdeck 9.9.9");
}

#[test]
fn a_wrong_checksum_never_installs() {
    let dir = tempfile::tempdir().unwrap();
    let source = release(dir.path(), "9.9.9", false);
    let app = installed(dir.path(), "0.1.0");
    assert!(install(&source, "0.1.0", &app).unwrap_err().contains("SHA-256"));
    assert_eq!(says(&app), "potterdeck 0.1.0");
    assert!(!dir.path().join("apps/PotterDeck.app.previous").exists());
}

#[test]
fn a_binary_that_reports_another_version_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let source = release(dir.path(), "1.0.0", true);
    let app = installed(dir.path(), "0.1.0");
    assert!(install(&source, "0.1.0", &app).unwrap_err().contains("no arranca"));
    assert_eq!(says(&app), "potterdeck 0.1.0");
}

#[test]
fn rollback_without_a_previous_version_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let app = installed(dir.path(), "0.1.0");
    assert!(rollback(&app).unwrap_err().contains("No hay una versión anterior"));
}
