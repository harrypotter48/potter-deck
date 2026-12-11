//! Resolve open targets relative to the invoking shell.
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Eq, PartialEq)]
pub enum OpenTarget {
    Folder(PathBuf),
    File { path: PathBuf, line: Option<u32> },
}

pub struct OpenRequest {
    pub pane: u64,
    pub target: OpenTarget,
}

pub fn resolve(cwd: &Path, argument: &OsStr) -> io::Result<OpenTarget> {
    let path = cwd.join(argument);
    match path.metadata() {
        Ok(metadata) if metadata.is_dir() => return Ok(OpenTarget::Folder(path.canonicalize()?)),
        Ok(metadata) if metadata.is_file() => {
            return Ok(OpenTarget::File {
                path: path.canonicalize()?,
                line: None,
            });
        }
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "La ruta no es un archivo ni una carpeta.",
            ));
        }
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        Err(_) => {}
    }
    let bytes = argument.as_bytes();
    let Some(colon) = bytes.iter().rposition(|&byte| byte == b':') else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "La ruta no existe.",
        ));
    };
    let line: u32 = std::str::from_utf8(&bytes[colon + 1..])
        .ok()
        .and_then(|line| line.parse().ok())
        .filter(|&line| line > 0)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "La línea debe ser un entero positivo.",
            )
        })?;
    if colon == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Falta el archivo antes de la línea.",
        ));
    }
    let path = cwd
        .join(OsStr::from_bytes(&bytes[..colon]))
        .canonicalize()?;
    if !path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "La línea solo se aplica a archivos.",
        ));
    }
    Ok(OpenTarget::File {
        path,
        line: Some(line),
    })
}
