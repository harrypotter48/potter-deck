//! App-owned configuration and storage paths for Fresh.
use std::fs;
use std::io::{self, Write};

use crate::config::app_directory;
use std::path::PathBuf;

const DEFAULT_SETTINGS: &str = r#"{
  "version": 1,
  "auto_attach": false,
  "active_keybinding_map": "default",
  "file_explorer": { "side": "right", "preview_tabs": false },
  "editor": { "restore_previous_session": false, "hot_exit": false },
  "keybindings": [{ "key": "p", "modifiers": ["ctrl"], "action": "quick_open_files" }]
}
"#;

pub(super) fn config_file() -> io::Result<PathBuf> {
    let dir = app_directory("XDG_CONFIG_HOME", "Library/Application Support")?;
    fs::create_dir_all(&dir)?;
    let path = dir.join("fresh.json");
    if !path.exists() {
        let mut settings = tempfile::NamedTempFile::new_in(&dir)?;
        settings.write_all(DEFAULT_SETTINGS.as_bytes())?;
        match settings.persist_noclobber(&path) {
            Ok(_) => {}
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.error),
        }
    }
    path.canonicalize()
}

pub(super) fn cache_directory() -> io::Result<PathBuf> {
    app_directory("XDG_CACHE_HOME", "Library/Caches")
}
