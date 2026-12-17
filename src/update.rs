//! Actualización desde GitHub Releases (spec 014, RF-5 a RF-9).
//! Descarga con `curl`, verifica con `shasum` y descomprime con `ditto`: todo viene con macOS.
//! Nada del zip se ejecuta hasta que su SHA-256 coincide.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::term::VERSION;

const REPO: &str = "harrypotter48/potter-deck";
const TARGET: &str = "aarch64-apple-darwin";

/// De dónde salen las releases. Solo `official()` se usa fuera de las pruebas (RF-9).
pub struct Source {
    /// Respuesta JSON de «última release» (lleva `tag_name`).
    pub latest: String,
    /// Prefijo de descargas: `<prefijo>/vX.Y.Z/<archivo>`.
    pub downloads: String,
    /// Protocolo que `curl` puede seguir.
    pub proto: &'static str,
}

impl Source {
    pub fn official() -> Source {
        Source {
            latest: format!("https://api.github.com/repos/{REPO}/releases/latest"),
            downloads: format!("https://github.com/{REPO}/releases/download"),
            proto: "=https",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Check {
    UpToDate,
    Newer(String),
}

/// `1.2.3` o `v1.2.3` → (1, 2, 3). Cualquier otra forma se rechaza.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let version = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(version)
}

fn fetch(source: &Source, url: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("/usr/bin/curl")
        .args(["--fail", "--silent", "--show-error", "--location", "--proto", source.proto])
        .args(["--proto-redir", source.proto, "--connect-timeout", "10", "--max-time", "120"])
        .args(["--max-filesize", "104857600", "--user-agent", "potterdeck-update", url])
        .output()
        .map_err(|error| format!("No se pudo ejecutar curl: {error}"))?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        return Err(format!("No se pudo descargar {url}: {}", why.trim()));
    }
    Ok(output.stdout)
}

fn latest_tag(source: &Source) -> Result<String, String> {
    let body = String::from_utf8_lossy(&fetch(source, &source.latest)?).into_owned();
    let invalid = || "La respuesta de GitHub no trae una versión válida.".to_string();
    let after = body.split("\"tag_name\"").nth(1).ok_or_else(invalid)?;
    let tag = after.split('"').nth(1).ok_or_else(invalid)?;
    parse_version(tag).ok_or_else(invalid)?;
    Ok(tag.trim_start_matches('v').to_string())
}

pub fn check(source: &Source, current: &str) -> Result<Check, String> {
    let latest = latest_tag(source)?;
    let newer = parse_version(&latest) > parse_version(current);
    Ok(if newer { Check::Newer(latest) } else { Check::UpToDate })
}

fn sha256(file: &Path) -> Result<String, String> {
    let output = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(file)
        .output()
        .map_err(|error| format!("No se pudo ejecutar shasum: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.split_whitespace().next().map(str::to_lowercase).ok_or("shasum no devolvió nada.".into())
}

fn previous_of(app: &Path) -> PathBuf {
    let mut name = app.as_os_str().to_owned();
    name.push(".previous");
    PathBuf::from(name)
}

/// Descarga, verifica, prueba y solo entonces reemplaza `app`. Si algo falla, `app` queda intacta.
pub fn install(source: &Source, current: &str, app: &Path) -> Result<Check, String> {
    let version = match check(source, current)? {
        Check::UpToDate => return Ok(Check::UpToDate),
        Check::Newer(version) => version,
    };
    let parent = app.parent().ok_or("La app instalada no tiene carpeta.")?;
    let work = tempfile::Builder::new()
        .prefix(".potterdeck-update-")
        .tempdir_in(parent)
        .map_err(|error| format!("No se puede escribir junto a la app: {error}"))?;

    let name = format!("PotterDeck-{version}-{TARGET}.zip");
    let base = format!("{}/v{version}", source.downloads);
    let zip = work.path().join(&name);
    fs::write(&zip, fetch(source, &format!("{base}/{name}"))?).map_err(|e| e.to_string())?;
    let listed = fetch(source, &format!("{base}/{name}.sha256"))?;
    let expected = String::from_utf8_lossy(&listed)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_lowercase();
    if expected.len() != 64 || expected != sha256(&zip)? {
        return Err("El SHA-256 de la descarga no coincide: no se instala nada.".into());
    }

    let extracted = work.path().join("extracted");
    let status = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(&zip)
        .arg(&extracted)
        .status()
        .map_err(|error| format!("No se pudo ejecutar ditto: {error}"))?;
    let fresh = extracted.join("PotterDeck.app");
    let binary = fresh.join("Contents/MacOS/potterdeck");
    if !status.success() || !binary.is_file() {
        return Err("El paquete descargado no es una app de PotterDeck.".into());
    }
    let said = Command::new(&binary).arg("--version").output().map_err(|e| e.to_string())?;
    if String::from_utf8_lossy(&said.stdout).trim() != format!("potterdeck {version}") {
        return Err(format!("La app descargada no arranca como la versión {version}."));
    }

    let previous = previous_of(app);
    let _ = fs::remove_dir_all(&previous);
    fs::rename(app, &previous).map_err(|error| format!("No se pudo apartar la versión actual: {error}"))?;
    if let Err(error) = fs::rename(&fresh, app) {
        let _ = fs::rename(&previous, app);
        return Err(format!("No se pudo instalar la versión nueva: {error}"));
    }
    Ok(Check::Newer(version))
}

/// Intercambia la app con `PotterDeck.app.previous` (volver a ejecutarlo avanza de nuevo).
pub fn rollback(app: &Path) -> Result<(), String> {
    let previous = previous_of(app);
    if !previous.is_dir() {
        return Err("No hay una versión anterior guardada.".into());
    }
    let parent = app.parent().ok_or("La app instalada no tiene carpeta.")?;
    let spare = parent.join(".PotterDeck.app.swap");
    let _ = fs::remove_dir_all(&spare);
    fs::rename(app, &spare).map_err(|e| e.to_string())?;
    if let Err(error) = fs::rename(&previous, app) {
        let _ = fs::rename(&spare, app);
        return Err(error.to_string());
    }
    fs::rename(&spare, &previous).map_err(|e| e.to_string())
}

/// Avisos sobre herramientas con el manifiesto de la release `version` (RF-13). Una release
/// sin manifiesto, o sin red, no da avisos: es solo un consejo, nunca frena la actualización.
pub fn tool_notes(source: &Source, version: &str, env: &crate::tools::Env) -> Vec<String> {
    let Ok(body) = fetch(source, &format!("{}/v{version}/ecosystem.toml", source.downloads)) else {
        return Vec::new();
    };
    crate::tools::below_minimum(env, &String::from_utf8_lossy(&body))
}

fn print_tool_notes(notes: &[String]) {
    if !notes.is_empty() {
        println!("Esta versión exige herramientas más nuevas:");
        for note in notes {
            println!("  ⚠ {note}");
        }
        println!("Ejecuta `potterdeck doctor --update` (o `episkey`) para dejarlas al día.");
    }
}

/// `…/PotterDeck.app/Contents/MacOS/potterdeck` → `…/PotterDeck.app`.
pub fn installed_app() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().and_then(|path| path.canonicalize()).map_err(|e| e.to_string())?;
    exe.ancestors()
        .nth(3)
        .filter(|path| path.extension().is_some_and(|ext| ext == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "`update` solo funciona desde la app instalada (PotterDeck.app).".into())
}

/// `update [--check|--rollback]`.
pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["--check"] => match check(&Source::official(), VERSION)? {
            Check::UpToDate => println!("PotterDeck {VERSION} está al día."),
            Check::Newer(latest) => {
                println!("Hay una versión nueva: {latest} (tienes {VERSION}). Ejecuta `potterdeck update`.");
                print_tool_notes(&tool_notes(&Source::official(), &latest, &crate::tools::Env::real()));
            }
        },
        ["--rollback"] => {
            rollback(&installed_app()?)?;
            println!("Versión anterior restaurada. Reinicia PotterDeck para usarla.");
        }
        [] => match install(&Source::official(), VERSION, &installed_app()?)? {
            Check::UpToDate => println!("PotterDeck {VERSION} está al día."),
            Check::Newer(latest) => {
                println!("Actualizado a {latest}. Reinicia PotterDeck para usarla; `update --rollback` vuelve a {VERSION}.");
                print_tool_notes(&tool_notes(&Source::official(), &latest, &crate::tools::Env::real()));
            }
        },
        _ => return Err("Uso: update [--check | --rollback]".into()),
    }
    Ok(())
}

// ---- Modo y comprobación automática (RF-10 a RF-12) ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Remind,
    Auto,
    Off,
}

impl Mode {
    pub fn parse(text: &str) -> Option<Mode> {
        match text.trim().to_lowercase().as_str() {
            "remind" => Some(Mode::Remind),
            "auto" => Some(Mode::Auto),
            "off" => Some(Mode::Off),
            _ => None,
        }
    }
}

const DAY: u64 = 24 * 60 * 60;

/// Lo que la comprobación automática recuerda entre arranques.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct State {
    /// Segundos Unix de la última consulta.
    pub last_check: u64,
    /// Última versión de la que ya se avisó.
    pub notified: Option<String>,
    /// Versión más nueva conocida (para la paleta).
    pub available: Option<String>,
}

impl State {
    pub fn parse(text: &str) -> State {
        let mut state = State::default();
        for line in text.lines() {
            match line.split_once('=') {
                Some(("last_check", value)) => state.last_check = value.trim().parse().unwrap_or(0),
                Some(("notified", value)) if !value.trim().is_empty() => state.notified = Some(value.trim().into()),
                Some(("available", value)) if !value.trim().is_empty() => state.available = Some(value.trim().into()),
                _ => {}
            }
        }
        state
    }

    pub fn to_text(&self) -> String {
        format!(
            "last_check={}\nnotified={}\navailable={}\n",
            self.last_check,
            self.notified.as_deref().unwrap_or(""),
            self.available.as_deref().unwrap_or("")
        )
    }

    fn due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_check) >= DAY
    }
}

/// Junto a `config.toml`; `POTTERDECK_UPDATE_STATE` lo cambia (pruebas).
pub fn state_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("POTTERDECK_UPDATE_STATE").map(PathBuf::from) {
        return Some(path);
    }
    Some(crate::config::app_directory("XDG_CONFIG_HOME", "Library/Application Support").ok()?.join("update-state.txt"))
}

pub fn load_state() -> State {
    state_path().and_then(|path| fs::read_to_string(path).ok()).map(|text| State::parse(&text)).unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nada que decir (no tocaba, al día, ya avisado, `off` o sin red).
    Quiet,
    /// Hay una versión nueva y es la primera vez que se avisa.
    Remind(String),
    /// Se instaló; se aplica al reiniciar.
    Applied(String),
}

/// Una pasada de la comprobación automática. Los fallos son silenciosos: no se devuelven (RF-12).
pub fn auto_check(source: &Source, mode: Mode, current: &str, app: Option<&Path>, state_file: &Path, now: u64) -> Outcome {
    if mode == Mode::Off {
        return Outcome::Quiet;
    }
    let mut state = fs::read_to_string(state_file).map(|text| State::parse(&text)).unwrap_or_default();
    if !state.due(now) {
        return Outcome::Quiet;
    }
    let save = |state: &State| {
        let _ = crate::layout::write_atomic(state_file, &state.to_text());
    };
    // Se anota la consulta aunque falle, para no insistir contra una red caída más de una vez al día.
    state.last_check = now;
    let latest = match check(source, current) {
        Ok(Check::Newer(latest)) => latest,
        Ok(Check::UpToDate) => {
            state.available = None;
            save(&state);
            return Outcome::Quiet;
        }
        Err(error) => {
            eprintln!("PotterDeck: comprobación de versión omitida: {error}");
            save(&state);
            return Outcome::Quiet;
        }
    };
    state.available = Some(latest.clone());
    let auto_app = app.filter(|_| mode == Mode::Auto);
    let outcome = if let Some(app) = auto_app {
        match install(source, current, app) {
            Ok(Check::Newer(version)) => Outcome::Applied(version),
            Ok(Check::UpToDate) => Outcome::Quiet,
            Err(error) => {
                eprintln!("PotterDeck: actualización automática omitida: {error}");
                Outcome::Quiet
            }
        }
    } else if state.notified.as_deref() != Some(latest.as_str()) {
        Outcome::Remind(latest.clone())
    } else {
        Outcome::Quiet
    };
    if outcome != Outcome::Quiet {
        state.notified = Some(latest);
    }
    save(&state);
    outcome
}

/// Lanza la comprobación sin bloquear el arranque y avisa desde el hilo principal.
pub fn spawn_background(announce: fn(&str)) {
    let mode = crate::config::current().update_mode;
    if mode == Mode::Off {
        return;
    }
    std::thread::spawn(move || {
        let Some(state_file) = state_path() else { return };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let app = installed_app().ok();
        let message = match auto_check(&Source::official(), mode, VERSION, app.as_deref(), &state_file, now) {
            Outcome::Quiet => return,
            Outcome::Remind(version) => format!("Hay una versión nueva: {version}. Ejecuta `potterdeck update` o usa la paleta."),
            Outcome::Applied(version) => format!("Se actualizó a {version}. Se aplica al reiniciar PotterDeck."),
        };
        dispatch2::DispatchQueue::main().exec_async(move || announce(&message));
    });
}
