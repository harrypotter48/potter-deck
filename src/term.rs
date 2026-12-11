//! Command-line interface shared by the alohamora and term names.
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

pub fn invoked_as_command() -> bool {
    command_name().is_some_and(|name| name == "alohamora" || name == "term")
}

fn command_name() -> Option<OsString> {
    Path::new(&env::args_os().next()?)
        .file_name()
        .map(OsStr::to_owned)
}

const USAGE: &str = "Uso: alohamora <carpeta | archivo[:línea]> · term open <destino> · term config [path|check|default]";

pub fn run_command(args: &[OsString]) -> Result<(), String> {
    let name = command_name();
    if name.as_deref().is_some_and(|name| name == "term")
        && args.first().is_some_and(|word| word == "config")
    {
        return config_command(&args[1..]);
    }
    let argument = match (name.as_deref(), args) {
        (Some(name), [path]) if name == "alohamora" => path,
        (Some(name), [open, path]) if name == "term" && open == "open" => path,
        _ => return Err(USAGE.into()),
    };
    let cwd = env::current_dir().map_err(|error| error.to_string())?;
    let target = resolve(&cwd, argument).map_err(|error| error.to_string())?;
    open_in_deck(target)
}

fn open_in_deck(target: OpenTarget) -> Result<(), String> {
    let pane = env::var(PANE_ENV)
        .ok()
        .and_then(|id| id.parse().ok())
        .ok_or("Ejecuta este comando desde un shell de PotterDeck.")?;
    let socket = env::var_os(SOCKET_ENV).ok_or("PotterDeck no está disponible.")?;
    send_open(Path::new(&socket), OpenRequest { pane, target })
}

fn config_command(args: &[OsString]) -> Result<(), String> {
    let words: Vec<_> = args.iter().map(|word| word.to_string_lossy()).collect();
    match words.iter().map(|word| &**word).collect::<Vec<_>>()[..] {
        [] => {
            let path = config::ensure_default_file().map_err(|error| error.to_string())?;
            if env::var_os(SOCKET_ENV).is_some() {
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
                println!("OK · {}", path.display());
                return Ok(());
            }
            for warning in &warnings {
                eprintln!("{warning}");
            }
            Err(format!("{} aviso(s) en {}", warnings.len(), path.display()))
        }
        _ => Err(USAGE.into()),
    }
}
