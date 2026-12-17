//! Provision the pinned, verified Fresh executable in PotterDeck's cache.
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::{env, fs};

pub(super) const VERSION: &str = "0.5.11";
static INSTALL: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
struct Release {
    platform: &'static str,
    sha256: &'static str,
}

fn release() -> io::Result<Release> {
    let release = match std::env::consts::ARCH {
        "aarch64" => Release {
            platform: "aarch64-apple-darwin",
            sha256: "25e98007fdc390850ea9137bf6c2c9065cb961d839a397ff3af404885cb6e594",
        },
        "x86_64" => Release {
            platform: "x86_64-apple-darwin",
            sha256: "8913a76994373d3886809972670b4e864025726f621f54aa95658c38fd15c246",
        },
        arch => {
            return Err(io::Error::other(format!(
                "Fresh no está disponible para {arch}."
            )));
        }
    };
    Ok(release)
}

impl Release {
    fn base(self) -> String {
        format!("fresh-editor-{}", self.platform)
    }

    fn url(self) -> String {
        format!(
            "https://github.com/sinelaw/fresh/releases/download/v{VERSION}/{}.tar.xz",
            self.base()
        )
    }
}

pub(super) fn locate() -> io::Result<Option<PathBuf>> {
    if let Some(path) = env::var_os("POTTERDECK_FRESH") {
        let path = PathBuf::from(path);
        return path.canonicalize().and_then(|path| {
            if executable(&path) {
                Ok(Some(path))
            } else {
                Err(io::Error::other(
                    "POTTERDECK_FRESH no apunta a un ejecutable.",
                ))
            }
        });
    }

    let sibling = env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join("fresh")));
    let path = env::var_os("PATH").unwrap_or_default();
    let candidates = sibling
        .into_iter()
        .chain(env::split_paths(&path).map(|path| path.join("fresh")))
        .chain([
            "/opt/homebrew/bin/fresh".into(),
            "/usr/local/bin/fresh".into(),
        ]);
    if let Some(path) = candidates
        .filter_map(|path| path.canonicalize().ok())
        .find(|path| executable(path) && crate::tools::meets_minimum("fresh", path))
    {
        return Ok(Some(path));
    }
    Ok(None)
}

pub fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

pub fn managed_path(cache: &Path) -> io::Result<PathBuf> {
    Ok(cache
        .join("Fresh")
        .join(VERSION)
        .join(release()?.platform)
        .join("fresh"))
}

pub fn provision(cache: &Path) -> io::Result<PathBuf> {
    let _lock = INSTALL
        .lock()
        .map_err(|_| io::Error::other("La instalación de Fresh no terminó correctamente."))?;
    let path = managed_path(cache)?;
    if executable(&path) {
        return Ok(path);
    }
    let directory = path.parent().expect("managed executable has a directory");
    fs::create_dir_all(directory)?;
    let archive = tempfile::NamedTempFile::new_in(directory)?;
    let release = release()?;
    run(
        Command::new("/usr/bin/curl")
            .args([
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--connect-timeout",
                "10",
                "--max-time",
                "90",
                "--max-filesize",
                "104857600",
                "--output",
            ])
            .arg(archive.path())
            .arg(release.url()),
        "No se pudo descargar Fresh",
    )?;
    install_archive(release, archive.path(), &path)?;
    Ok(path)
}

fn install_archive(release: Release, archive: &Path, path: &Path) -> io::Result<()> {
    let checksum = run(
        Command::new("/usr/bin/shasum")
            .args(["-a", "256"])
            .arg(archive),
        "No se pudo verificar Fresh",
    )?;
    if checksum.split_whitespace().next() != Some(release.sha256) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "El SHA-256 de Fresh no coincide.",
        ));
    }

    let directory = path.parent().expect("managed executable has a directory");
    let staged = tempfile::NamedTempFile::new_in(directory)?;
    run(
        Command::new("/usr/bin/tar")
            .arg("-xOf")
            .arg(archive)
            .arg(format!("{}/fresh", release.base()))
            .stdout(Stdio::from(staged.reopen()?)),
        "No se pudo extraer Fresh",
    )?;
    if staged.as_file().metadata()?.len() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "El ejecutable de Fresh está vacío.",
        ));
    }
    staged
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o755))?;
    staged.as_file().sync_all()?;
    // Concurrent instances can only publish binaries from the same verified release.
    staged.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn run(command: &mut Command, message: &str) -> io::Result<String> {
    let output = command.output()?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!("{message}: {}", error.trim())));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corrupted_release_is_never_published() {
        let temporary = tempfile::tempdir().unwrap();
        let archive = temporary.path().join("bad.tar.xz");
        fs::write(&archive, b"corrupted").unwrap();
        let destination = temporary.path().join("fresh");
        let error = install_archive(release().unwrap(), &archive, &destination).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(!destination.exists());
    }
}
