//! Startup files that make a `zsh` pane report each command (OSC 133) without touching the user's files.
//!
//! `ZDOTDIR` points here; each file loads the user's own first, from the directory they really use,
//! and `.zshrc` then adds the hooks and gives `ZDOTDIR` back to the user's value.
use std::fs;
use std::io;
use std::path::Path;

/// Where the user's own `ZDOTDIR` is remembered ("" when they had none).
pub const USER_ZDOTDIR_ENV: &str = "POTTERDECK_USER_ZDOTDIR";

const ZSHENV: &str = r#"# PotterDeck: carga tu .zshenv.
_potterdeck_dir="$ZDOTDIR"
ZDOTDIR="${POTTERDECK_USER_ZDOTDIR:-$HOME}"
[[ -f "$ZDOTDIR/.zshenv" ]] && source "$ZDOTDIR/.zshenv"
# Si tu .zshenv cambió ZDOTDIR, ese es el directorio que usarán los demás archivos.
[[ "$ZDOTDIR" != "${POTTERDECK_USER_ZDOTDIR:-$HOME}" ]] && POTTERDECK_USER_ZDOTDIR="$ZDOTDIR"
ZDOTDIR="$_potterdeck_dir"
"#;

fn forward(name: &str) -> String {
    format!(
        r#"# PotterDeck: carga tu {name}.
_potterdeck_dir="$ZDOTDIR"
ZDOTDIR="${{POTTERDECK_USER_ZDOTDIR:-$HOME}}"
[[ -f "$ZDOTDIR/{name}" ]] && source "$ZDOTDIR/{name}"
ZDOTDIR="$_potterdeck_dir"
"#
    )
}

const ZSHRC: &str = r#"# PotterDeck: carga tu .zshrc y añade las marcas OSC 133 (inicio y fin de cada comando).
_potterdeck_dir="$ZDOTDIR"
ZDOTDIR="${POTTERDECK_USER_ZDOTDIR:-$HOME}"
# /etc/zshrc fija HISTFILE con el directorio de PotterDeck; el historial es el tuyo.
[[ -z "$HISTFILE" || "$HISTFILE" == "$_potterdeck_dir/.zsh_history" ]] && HISTFILE="$ZDOTDIR/.zsh_history"
[[ -f "$ZDOTDIR/.zshrc" ]] && source "$ZDOTDIR/.zshrc"

_potterdeck_preexec() { printf '\e]133;C;%s\a' "${1//[[:cntrl:]]/ }"; }
_potterdeck_precmd() { printf '\e]133;D;%d\a\e]133;A\a' "$?"; }
autoload -Uz add-zsh-hook
add-zsh-hook preexec _potterdeck_preexec
# Al principio de la lista, para leer el código de salida antes de que otro gancho lo cambie.
precmd_functions=(_potterdeck_precmd ${precmd_functions:#_potterdeck_precmd})

# Los procesos hijos y los shells anidados ven el ZDOTDIR que tú tenías.
if [[ -n "$POTTERDECK_USER_ZDOTDIR" ]]; then ZDOTDIR="$POTTERDECK_USER_ZDOTDIR"; else unset ZDOTDIR; fi
unset POTTERDECK_USER_ZDOTDIR _potterdeck_dir
"#;

pub fn write_startup_files(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::write(dir.join(".zshenv"), ZSHENV)?;
    fs::write(dir.join(".zprofile"), forward(".zprofile"))?;
    fs::write(dir.join(".zshrc"), ZSHRC)?;
    fs::write(dir.join(".zlogin"), forward(".zlogin"))?;
    Ok(())
}
