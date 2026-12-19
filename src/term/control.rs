//! Own the private Unix socket and encode local open requests.
use std::env;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::symlink;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::{Command, OpenRequest, OpenTarget, PANE_ENV, Request, SOCKET_ENV};

const MAX_PATH_BYTES: usize = 16_384;
/// A Wand reply can list many panes; it is still bounded.
const MAX_REPLY_BYTES: usize = 1 << 20;
const TIMEOUT: Duration = Duration::from_secs(5);

pub struct Control {
    directory: tempfile::TempDir,
    stopping: Arc<AtomicBool>,
}

impl Control {
    pub fn new(
        executable: &Path,
        // An empty `Ok` answers `OK`; any other text is sent as the reply (Wand JSON).
        receive: impl Fn(Request) -> Result<String, String> + Send + 'static,
    ) -> io::Result<Self> {
        // A short, private directory also keeps the socket below Darwin's path limit.
        let directory = tempfile::Builder::new()
            .prefix("potterdeck-")
            .tempdir_in("/tmp")?;
        for name in super::COMMANDS {
            symlink(executable, directory.path().join(name))?;
        }
        crate::session::zsh::write_startup_files(&directory.path().join("zsh"))?;
        let listener = UnixListener::bind(directory.path().join("control"))?;
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        std::thread::Builder::new()
            .name("PotterDeck term open".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(mut stream) = stream else { continue };
                    let _ = stream.set_read_timeout(Some(TIMEOUT));
                    let _ = stream.set_write_timeout(Some(TIMEOUT));
                    let result = read_request(&mut stream)
                        .map_err(|error| error.to_string())
                        .and_then(&receive);
                    let reply = match result {
                        Ok(text) if text.is_empty() => "OK".to_owned(),
                        Ok(text) => text,
                        Err(error) => format!("ERROR {error}"),
                    };
                    let _ = stream.write_all(reply.as_bytes());
                }
            })?;
        Ok(Self {
            directory,
            stopping,
        })
    }

    pub fn shell_env(&self, pane: u64) -> io::Result<Vec<(String, String)>> {
        let path = env::var_os("PATH").unwrap_or_default();
        let paths =
            std::iter::once(self.directory.path().to_owned()).chain(env::split_paths(&path));
        let path = env::join_paths(paths).map_err(io::Error::other)?;
        let mut env = vec![
            ("PATH".into(), path.to_string_lossy().into_owned()),
            (
                SOCKET_ENV.into(),
                self.directory
                    .path()
                    .join("control")
                    .to_string_lossy()
                    .into_owned(),
            ),
            (PANE_ENV.into(), pane.to_string()),
        ];
        if crate::config::current().command_marks {
            env.push((
                crate::session::zsh::USER_ZDOTDIR_ENV.into(),
                env::var("ZDOTDIR").unwrap_or_default(),
            ));
            env.push((
                "ZDOTDIR".into(),
                self.directory.path().join("zsh").to_string_lossy().into_owned(),
            ));
        }
        Ok(env)
    }

    pub fn stop(&self) {
        if !self.stopping.swap(true, Ordering::AcqRel) {
            let _ = UnixStream::connect(self.directory.path().join("control"));
            for name in std::iter::once("control").chain(super::COMMANDS) {
                let _ = std::fs::remove_file(self.directory.path().join(name));
            }
            let _ = std::fs::remove_dir_all(self.directory.path().join("zsh"));
            let _ = std::fs::remove_dir(self.directory.path());
        }
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Sends one Wand line and returns the JSON reply line.
pub(super) fn send_wand(socket: &Path, pane: u64, line: &[u8]) -> Result<String, String> {
    let mut stream = UnixStream::connect(socket)
        .map_err(|error| format!("No se pudo conectar a PotterDeck: {error}"))?;
    stream.set_read_timeout(Some(TIMEOUT)).map_err(|error| error.to_string())?;
    // Longer than the protocol limit so the server, not this client, explains the refusal.
    let line = &line[..line.len().min(2 * MAX_PATH_BYTES)];
    let mut bytes = Vec::with_capacity(13 + line.len());
    bytes.extend(pane.to_be_bytes());
    bytes.extend(0u32.to_be_bytes());
    bytes.push(3);
    bytes.extend(line);
    stream.write_all(&bytes).map_err(|error| error.to_string())?;
    stream.shutdown(Shutdown::Write).map_err(|error| error.to_string())?;
    let mut reply = String::new();
    stream
        .take(MAX_REPLY_BYTES as u64)
        .read_to_string(&mut reply)
        .map_err(|error| error.to_string())?;
    match reply.strip_prefix("ERROR ") {
        Some(error) => Err(error.to_owned()),
        None if reply.is_empty() => Err("PotterDeck no respondió.".into()),
        None => Ok(reply),
    }
}

pub(super) fn send(socket: &Path, request: Request) -> Result<(), String> {
    let mut stream = UnixStream::connect(socket)
        .map_err(|error| format!("No se pudo conectar a PotterDeck: {error}"))?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .map_err(|error| error.to_string())?;
    let (pane, line, tag, payload) = match request {
        Request::Open(OpenRequest { pane, target }) => match target {
            OpenTarget::Folder(path) => (pane, 0, 0, path.into_os_string().into_vec()),
            OpenTarget::File { path, line } => {
                (pane, line.unwrap_or(0), 1, path.into_os_string().into_vec())
            }
        },
        Request::Command { pane, command } => (pane, 0, 2, command.encode().into_bytes()),
        Request::Wand { pane, line } => (pane, 0, 3, line),
    };
    let path = &payload[..];
    if path.len() > MAX_PATH_BYTES {
        return Err("La ruta es demasiado larga.".into());
    }
    let mut bytes = Vec::with_capacity(13 + path.len());
    bytes.extend(pane.to_be_bytes());
    bytes.extend(line.to_be_bytes());
    bytes.push(tag);
    bytes.extend(path);
    stream
        .write_all(&bytes)
        .map_err(|error| error.to_string())?;
    stream
        .shutdown(Shutdown::Write)
        .map_err(|error| error.to_string())?;
    let mut reply = String::new();
    stream
        .take(MAX_PATH_BYTES as u64)
        .read_to_string(&mut reply)
        .map_err(|error| error.to_string())?;
    if reply == "OK" {
        Ok(())
    } else {
        Err(reply
            .strip_prefix("ERROR ")
            .filter(|text| !text.is_empty())
            .unwrap_or("PotterDeck no respondió.")
            .to_owned())
    }
}

fn read_request(stream: &mut UnixStream) -> io::Result<Request> {
    let mut header = [0; 13];
    stream.read_exact(&mut header)?;
    let pane = u64::from_be_bytes(header[..8].try_into().unwrap());
    let line = u32::from_be_bytes(header[8..12].try_into().unwrap());
    let mut payload = Vec::new();
    // A Wand line may be a little over the limit so the protocol itself can say so as JSON.
    let limit = if header[12] == 3 { 2 * MAX_PATH_BYTES } else { MAX_PATH_BYTES };
    stream
        .take((limit + 1) as u64)
        .read_to_end(&mut payload)?;
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "Solicitud de PotterDeck inválida.");
    if header[12] == 3 && line == 0 {
        return Ok(Request::Wand { pane, line: payload });
    }
    if payload.len() > MAX_PATH_BYTES {
        return Err(invalid());
    }
    if header[12] == 2 {
        let command = std::str::from_utf8(&payload)
            .ok()
            .and_then(Command::decode)
            .filter(|_| line == 0)
            .ok_or_else(invalid)?;
        return Ok(Request::Command { pane, command });
    }
    let path = PathBuf::from(OsString::from_vec(payload));
    if !path.is_absolute() {
        return Err(invalid());
    }
    let target = match header[12] {
        0 if line == 0 => OpenTarget::Folder(path),
        1 => OpenTarget::File {
            path,
            line: (line != 0).then_some(line),
        },
        _ => return Err(invalid()),
    };
    Ok(Request::Open(OpenRequest { pane, target }))
}
