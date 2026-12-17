//! Prepare a project or file launch for Fresh using PotterDeck's own settings.
mod install;
mod settings;

use std::io;
use std::path::{Path, PathBuf};

use alacritty_terminal::tty::Shell;

use crate::term::OpenTarget;

/// Fixed Fresh version (also listed in `ecosystem.toml`).
pub const PINNED: &str = install::VERSION;

pub fn cache_directory() -> io::Result<PathBuf> {
    settings::cache_directory()
}

pub fn managed_path(cache: &Path) -> io::Result<PathBuf> {
    install::managed_path(cache)
}

/// Downloads the pinned Fresh, verified by SHA-256, into `cache` (no-op if already there).
pub fn provision(cache: &Path) -> io::Result<PathBuf> {
    install::provision(cache)
}

pub struct Launch {
    pub directory: PathBuf,
    pub shell: Shell,
}

pub fn prepare(target: OpenTarget) -> io::Result<Launch> {
    let (directory, path, line, mode) = match target {
        OpenTarget::Folder(path) if path.is_dir() => (path.clone(), path, None, "--no-restore"),
        OpenTarget::File { path, line } if path.is_file() => {
            let directory = path
                .parent()
                .ok_or_else(|| io::Error::other("El archivo no tiene carpeta padre."))?;
            (directory.to_owned(), path, line, "--simple")
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "La ruta solicitada ya no está disponible.",
            ));
        }
    };
    let path = text_path(&path)?;
    let executable = match install::locate()? {
        Some(path) => path,
        None => install::provision(&settings::cache_directory()?)?,
    };
    let settings = settings::config_file()?;
    let mut args = vec![
        mode.into(),
        "--no-upgrade-check".into(),
        "--config".into(),
        text_path(&settings)?,
    ];
    if let Some(line) = line {
        args.push(format!("+{line}"));
    }
    args.push(path);
    Ok(Launch {
        directory,
        shell: Shell::new(text_path(&executable)?, args),
    })
}

fn text_path(path: &Path) -> io::Result<String> {
    path.to_str().map(str::to_owned).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Fresh requiere rutas de texto UTF-8.",
        )
    })
}
