//! Spell commands (alohamora, reparo, revelio, hechizos) and their `term` fallback.
mod control;
mod target;

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::config;
pub use control::Control;
use control::send_open;
pub use target::{OpenRequest, OpenTarget, resolve};

const SOCKET_ENV: &str = "POTTERDECK_SOCKET";
const PANE_ENV: &str = "POTTERDECK_PANE";

/// Names PotterDeck links into every shell's PATH.
pub const COMMANDS: [&str; 5] = ["alohamora", "reparo", "revelio", "hechizos", "term"];

const GRIMORIO: &str = "\
Grimorio de PotterDeck

  alohamora <ruta>   Abre una carpeta o archivo[:línea] en el modo IDE
  reparo             Abre config.toml para ajustar fuente, colores y atajos
  revelio            Revela errores ocultos en config.toml (valida el archivo)
  hechizos           Muestra este grimorio

Versión muggle: term open <ruta> · term config [path|check|default] · term help
";

pub fn invoked_as_command() -> bool {
    command_name().is_some_and(|name| COMMANDS.iter().any(|command| name == *command))
}

fn command_name() -> Option<OsString> {
    Path::new(&env::args_os().next()?)
        .file_name()
        .map(OsStr::to_owned)
}

const USAGE: &str = "Ese hechizo no existe. Prueba `hechizos` para ver el grimorio.";

pub fn run_command(args: &[OsString]) -> Result<(), String> {
    let name = command_name().unwrap_or_default();
    let name = name.to_string_lossy();
    let words: Vec<_> = args.iter().map(|word| word.to_string_lossy()).collect();
    let words: Vec<&str> = words.iter().map(|word| &**word).collect();
    match (&*name, &words[..]) {
        ("hechizos", []) | ("term", [] | ["help" | "--help" | "hechizos"]) => {
            print!("{GRIMORIO}");
            Ok(())
        }
        ("revelio", []) => config_command(&["check"]),
        ("reparo", rest) | ("term", ["config", rest @ ..]) => config_command(rest),
        ("alohamora", [_]) => open_path(&args[0]),
        ("alohamora", []) => Err("Alohomora necesita una puerta que abrir: alohamora <ruta>".into()),
        ("term", ["open", _]) => open_path(&args[1]),
        _ => Err(USAGE.into()),
    }
}

fn open_path(argument: &OsStr) -> Result<(), String> {
    let cwd = env::current_dir().map_err(|error| error.to_string())?;
    let target = resolve(&cwd, argument).map_err(|error| error.to_string())?;
    println!("¡Alohomora! Abriendo {}…", argument.to_string_lossy());
    open_in_deck(target)
}

fn open_in_deck(target: OpenTarget) -> Result<(), String> {
    let pane = env::var(PANE_ENV)
        .ok()
        .and_then(|id| id.parse().ok())
        .ok_or("Este hechizo solo funciona dentro de un panel de PotterDeck, muggle.")?;
    let socket = env::var_os(SOCKET_ENV).ok_or("PotterDeck no está disponible.")?;
    send_open(Path::new(&socket), OpenRequest { pane, target })
}

fn config_command(words: &[&str]) -> Result<(), String> {
    match words {
        [] => {
            let path = config::ensure_default_file().map_err(|error| error.to_string())?;
            if env::var_os(SOCKET_ENV).is_some() {
                println!("Un momento, muggle… abriendo el grimorio de configuración ✨");
                let path = path.canonicalize().map_err(|error| error.to_string())?;
                open_in_deck(OpenTarget::File { path, line: None })
            } else {
                println!("{}", path.display());
                Ok(())
            }
        }
        ["path"] => {
            println!("{}", config::path().map_err(|error| error.to_string())?.display());
            Ok(())
        }
        ["default"] => {
            print!("{}", config::TEMPLATE);
            Ok(())
        }
        ["check"] => {
            let path = config::path().map_err(|error| error.to_string())?;
            let (_, warnings) = config::load();
            if warnings.is_empty() {
                println!("Revelio: nada oculto, la configuración está en orden · {}", path.display());
                return Ok(());
            }
            for warning in &warnings {
                eprintln!("{warning}");
            }
            Err(format!("Revelio encontró {} problema(s) en {}", warnings.len(), path.display()))
        }
        _ => Err(USAGE.into()),
    }
}
