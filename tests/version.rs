//! Spec 014 RF-3/RF-4: la versión sale de `Cargo.toml` y la app empaquetada lleva la misma.
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[test]
fn the_binary_reports_the_cargo_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_potterdeck")).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), format!("potterdeck {VERSION}"));
}

#[test]
fn the_packaging_script_writes_the_same_version_in_the_plist() {
    let dest = tempfile::tempdir().unwrap();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/package-app.sh");
    let status = Command::new(script)
        .arg(env!("CARGO_BIN_EXE_potterdeck"))
        .arg(dest.path())
        .status()
        .unwrap();
    assert!(status.success());
    let plist = std::fs::read_to_string(dest.path().join("PotterDeck.app/Contents/Info.plist")).unwrap();
    assert_eq!(plist.matches(&format!("<string>{VERSION}</string>")).count(), 2);
    assert!(dest.path().join("PotterDeck.app/Contents/MacOS/potterdeck").is_file());
}
