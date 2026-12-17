//! Registro de herramientas externas (spec 015, RF-1, RF-2, RF-9 a RF-12).
//! Añadir una herramienta es añadir una entrada a `TOOLS`; `doctor` no cambia.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::Config;
use crate::config::toml::{self, Value};
use crate::update::parse_version;

/// Manifiesto embebido en el binario (también se adjunta a cada release).
pub const MANIFEST: &str = include_str!("../ecosystem.toml");

/// Dónde buscar: todo es inyectable para probar sin tocar el Mac real.
pub struct Env {
    pub home: PathBuf,
    pub cache: PathBuf,
    pub path: Vec<PathBuf>,
}

impl Env {
    pub fn real() -> Env {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let mut path: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|paths| std::env::split_paths(&paths).collect())
            .unwrap_or_default();
        // Una app abierta desde el Finder hereda un PATH mínimo.
        path.extend(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]);
        let cache = crate::fresh::cache_directory().unwrap_or_else(|_| home.join("Library/Caches"));
        Env { home, cache, path }
    }

    pub fn local_bin(&self) -> PathBuf {
        self.home.join(".local/bin")
    }

    pub fn on_path(&self, program: &str) -> Option<PathBuf> {
        self.path.iter().map(|dir| dir.join(program)).find(|path| is_executable(path))
    }
}

pub fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata().is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

pub enum Located {
    Found(PathBuf),
    /// Hay algo, pero no sirve (por ejemplo un enlace roto).
    Broken(String),
    Missing,
}

/// Reparación o actualización: devuelve qué hizo, o por qué no pudo.
pub type FixFn = fn(&Env, &Config) -> Result<String, String>;
pub type UpdateFn = fn(&Env) -> Result<String, String>;

pub struct Tool {
    /// Clave en `ecosystem.toml` (`[tools.<id>]`).
    pub id: &'static str,
    pub name: &'static str,
    pub purpose: &'static str,
    pub required: bool,
    /// Hechizo que la invoca (RF-14).
    pub spell: Option<&'static str>,
    pub locate: fn(&Env) -> Located,
    /// Orden que lo arregla, para mostrarla junto a un ✗.
    pub fix_hint: &'static str,
    /// Reparación no destructiva (RF-5); devuelve qué hizo.
    pub fix: Option<FixFn>,
    /// Actualización de una herramienta gestionada por PotterDeck (RF-8).
    pub update: Option<UpdateFn>,
}

pub const TOOLS: [Tool; 3] = [
    Tool {
        id: "zsh",
        name: "zsh",
        purpose: "shell de los paneles",
        required: true,
        spell: None,
        locate: locate_zsh,
        fix_hint: "es parte de macOS: reinstala las herramientas de línea de comandos",
        fix: None,
        update: None,
    },
    Tool {
        id: "fresh",
        name: "Fresh",
        purpose: "editor del modo IDE",
        required: false,
        spell: Some("alohamora"),
        locate: locate_fresh,
        fix_hint: "potterdeck doctor --fix",
        fix: Some(|env, _| install_fresh(env)),
        update: Some(install_fresh),
    },
    Tool {
        id: "mac-cleaner",
        name: "Mac Cleaner",
        purpose: "limpieza del Mac (`scourgify`)",
        required: false,
        spell: Some("scourgify"),
        locate: locate_mac_cleaner,
        fix_hint: "potterdeck doctor --fix (con [tools.mac-cleaner] repo en config.toml)",
        fix: Some(|env, config| rebuild(env, config, "mac-cleaner", "scripts/install-tui.sh")),
        update: None,
    },
];

fn locate_zsh(_: &Env) -> Located {
    let path = Path::new("/bin/zsh");
    if is_executable(path) { Located::Found(path.into()) } else { Located::Missing }
}

fn locate_fresh(env: &Env) -> Located {
    let on_path = env.on_path("fresh");
    // Igual que el modo IDE: una Fresh por debajo del mínimo se ignora a favor de la gestionada.
    if let Some(path) = on_path.clone().filter(|path| meets_minimum("fresh", path)) {
        return Located::Found(path);
    }
    match crate::fresh::managed_path(&env.cache) {
        Ok(path) if is_executable(&path) => Located::Found(path),
        _ => on_path.map_or(Located::Missing, Located::Found),
    }
}

/// Descarga la Fresh fijada (con SHA-256) en la caché de PotterDeck y dice qué versión quedó.
fn install_fresh(env: &Env) -> Result<String, String> {
    let path = crate::fresh::provision(&env.cache).map_err(|error| error.to_string())?;
    let version = version_of(&path).map_or("?".into(), |(a, b, c)| format!("{a}.{b}.{c}"));
    Ok(format!("Fresh {version} en {}", path.display()))
}

/// Reconstruye una herramienta con el script de su repositorio (`[tools.<id>] repo`).
fn rebuild(env: &Env, config: &Config, id: &str, script: &str) -> Result<String, String> {
    let repo = config
        .tool_repos
        .get(id)
        .ok_or_else(|| format!("falta [tools.{id}] repo en config.toml: no sé de dónde reconstruirla"))?;
    let repo = Path::new(repo);
    let script_path = repo.join(script);
    if !script_path.is_file() {
        return Err(format!("no existe {}", script_path.display()));
    }
    let output = Command::new("/bin/bash")
        .arg(&script_path)
        .current_dir(repo)
        .env("HOME", &env.home)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = stderr.lines().rev().take(3).collect();
        return Err(format!("{script} falló: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" / ")));
    }
    Ok(format!("reconstruida desde {}", repo.display()))
}

/// ¿Sirve este ejecutable según el mínimo del manifiesto? Sin versión legible se acepta.
pub fn meets_minimum(id: &str, program: &Path) -> bool {
    match (expectations(MANIFEST, id).minimum, version_of(program)) {
        (Some(minimum), Some(found)) => found >= minimum,
        _ => true,
    }
}

fn locate_mac_cleaner(env: &Env) -> Located {
    const PROGRAM: &str = "mac-cleaner-ui";
    if let Some(path) = env.on_path(PROGRAM) {
        return Located::Found(path);
    }
    let link = env.local_bin().join(PROGRAM);
    // `scourgify` también busca aquí, aunque ~/.local/bin no esté en el PATH.
    if is_executable(&link) {
        return Located::Found(link);
    }
    if link.symlink_metadata().is_ok() {
        return Located::Broken(format!("{} apunta a algo que no se puede ejecutar", link.display()));
    }
    Located::Missing
}

/// Versión que declara la herramienta con `--version` (RF-10): el primer token con forma `X.Y.Z`.
pub fn version_of(program: &Path) -> Option<(u64, u64, u64)> {
    let output = Command::new(program).arg("--version").stdin(std::process::Stdio::null()).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).split_whitespace().find_map(parse_version)
}

/// Lo que dice el manifiesto de una herramienta.
#[derive(Default, Debug, PartialEq)]
pub struct Expect {
    pub pinned: Option<(u64, u64, u64)>,
    pub minimum: Option<(u64, u64, u64)>,
    pub requires_potterdeck: Option<(u64, u64, u64)>,
}

pub fn expectations(manifest: &str, id: &str) -> Expect {
    let (entries, _) = toml::parse(manifest);
    let section = format!("tools.{id}");
    let find = |key: &str| {
        entries.iter().find_map(|entry| match (&entry.value, entry.section == section && entry.key == key) {
            (Value::Text(text), true) => parse_version(text),
            _ => None,
        })
    };
    Expect { pinned: find("pinned"), minimum: find("minimum"), requires_potterdeck: find("requires_potterdeck") }
}

/// Herramientas instaladas que quedan por debajo del mínimo de un manifiesto (RF-13).
/// Solo lee: el arreglo es `potterdeck doctor --update`.
pub fn below_minimum(env: &Env, manifest: &str) -> Vec<String> {
    let mut notes = Vec::new();
    for tool in &TOOLS {
        let Some(minimum) = expectations(manifest, tool.id).minimum else { continue };
        let Located::Found(path) = (tool.locate)(env) else { continue };
        let Some(found) = version_of(&path) else { continue };
        if found < minimum {
            let show = |(a, b, c): (u64, u64, u64)| format!("{a}.{b}.{c}");
            notes.push(format!("{} {} está por debajo del mínimo {}", tool.name, show(found), show(minimum)));
        }
    }
    notes
}
