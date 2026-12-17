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

// ---- Modo y comprobación automática (RF-10 a RF-12, INV-3) ----
use potterdeck::update::{Mode, Outcome, State, auto_check};

const DAY: u64 = 86_400;

#[test]
fn the_mode_defaults_to_remind_and_is_read_from_the_file() {
    assert_eq!(potterdeck::config::Config::default().update_mode, Mode::Remind);
    let (parsed, _) = potterdeck::config::parse("[update]\nmode = \"auto\"\n");
    assert_eq!(parsed.update_mode, Mode::Auto);
    let (bad, warnings) = potterdeck::config::parse("[update]\nmode = \"siempre\"\n");
    assert_eq!(bad.update_mode, Mode::Remind);
    assert!(warnings.iter().any(|warning| warning.contains("siempre")));
}

#[test]
fn remind_warns_once_per_version_and_checks_at_most_daily() {
    let dir = tempfile::tempdir().unwrap();
    let source = release(dir.path(), "9.9.9", true);
    let app = installed(dir.path(), "0.1.0");
    let state = dir.path().join("state.txt");
    let run = |now| auto_check(&source, Mode::Remind, "0.1.0", Some(&app), &state, now);
    assert_eq!(run(1_000_000), Outcome::Remind("9.9.9".into()));
    assert_eq!(run(1_000_000 + 60), Outcome::Quiet, "no consulta dos veces en un día");
    assert_eq!(run(1_000_000 + DAY + 1), Outcome::Quiet, "ya avisó de esa versión");
    assert_eq!(says(&app), "potterdeck 0.1.0", "remind nunca instala");
    let saved = State::parse(&fs::read_to_string(&state).unwrap());
    assert_eq!(saved.available.as_deref(), Some("9.9.9"));
}

#[test]
fn auto_installs_and_off_does_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let source = release(dir.path(), "9.9.9", true);
    let app = installed(dir.path(), "0.1.0");
    let state = dir.path().join("state.txt");
    assert_eq!(auto_check(&source, Mode::Off, "0.1.0", Some(&app), &state, 1_000_000), Outcome::Quiet);
    assert!(!state.exists());
    assert_eq!(says(&app), "potterdeck 0.1.0");
    assert_eq!(
        auto_check(&source, Mode::Auto, "0.1.0", Some(&app), &state, 1_000_000),
        Outcome::Applied("9.9.9".into())
    );
    assert_eq!(says(&app), "potterdeck 9.9.9");
}

#[test]
fn a_network_failure_is_silent_and_not_retried_the_same_day() {
    let dir = tempfile::tempdir().unwrap();
    let source = Source {
        latest: format!("file://{}/missing.json", dir.path().display()),
        downloads: format!("file://{}/dl", dir.path().display()),
        proto: "=file",
    };
    let state = dir.path().join("state.txt");
    assert_eq!(auto_check(&source, Mode::Remind, "0.1.0", None, &state, 5_000_000), Outcome::Quiet);
    assert_eq!(State::parse(&fs::read_to_string(&state).unwrap()).last_check, 5_000_000);
}

// ---- Avisos de herramientas (spec 015, RF-13) ----
#[test]
fn update_notes_tools_below_the_new_minimum_and_stays_quiet_without_a_manifest() {
    use potterdeck::tools::Env;
    let dir = tempfile::tempdir().unwrap();
    let source = release(dir.path(), "9.9.9", true);
    let bin = dir.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let fresh = bin.join("fresh");
    fs::write(&fresh, "#!/bin/sh\necho 'fresh 0.4.0'\n").unwrap();
    Command::new("chmod").arg("755").arg(&fresh).status().unwrap();
    let env = Env { home: dir.path().join("home"), cache: dir.path().join("cache"), path: vec![bin] };

    // Sin manifiesto en la release (como las anteriores a la 015): sin avisos.
    assert!(potterdeck::update::tool_notes(&source, "9.9.9", &env).is_empty());

    fs::write(dir.path().join("dl/v9.9.9/ecosystem.toml"), "[tools.fresh]\nminimum = \"0.6.0\"\n").unwrap();
    let notes = potterdeck::update::tool_notes(&source, "9.9.9", &env);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("Fresh 0.4.0") && notes[0].contains("0.6.0"));

    fs::write(dir.path().join("dl/v9.9.9/ecosystem.toml"), "[tools.fresh]\nminimum = \"0.4.0\"\n").unwrap();
    assert!(potterdeck::update::tool_notes(&source, "9.9.9", &env).is_empty());
}
