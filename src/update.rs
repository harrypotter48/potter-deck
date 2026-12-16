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
            Check::Newer(latest) => println!("Hay una versión nueva: {latest} (tienes {VERSION}). Ejecuta `potterdeck update`."),
        },
        ["--rollback"] => {
            rollback(&installed_app()?)?;
            println!("Versión anterior restaurada. Reinicia PotterDeck para usarla.");
        }
        [] => match install(&Source::official(), VERSION, &installed_app()?)? {
            Check::UpToDate => println!("PotterDeck {VERSION} está al día."),
            Check::Newer(latest) => println!("Actualizado a {latest}. Reinicia PotterDeck para usarla; `update --rollback` vuelve a {VERSION}."),
        },
        _ => return Err("Uso: update [--check | --rollback]".into()),
    }
    Ok(())
}
