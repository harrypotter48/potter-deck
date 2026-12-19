//! Spell commands (alohamora, reparo, revelio, hechizos) and their `term` fallback.
mod command;
mod control;
mod target;

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::{config, layout};
pub use control::Control;
use control::send;
pub use command::{Command, Direction, Focus, Request, Space, neighbor};
pub use target::{OpenRequest, OpenTarget, resolve};

const SOCKET_ENV: &str = "POTTERDECK_SOCKET";
const PANE_ENV: &str = "POTTERDECK_PANE";

/// Names PotterDeck links into every shell's PATH.
pub const COMMANDS: [&str; 15] = [
    "alohamora", "reparo", "revelio", "hechizos", "geminio", "evanesco", "portus", "accio", "pensieve",
    "colovaria", "scourgify", "diagnosticum", "episkey", "legilimens", "term",
];

const GRIMORIO: &str = "\
Grimorio de PotterDeck

  alohamora <ruta>   Abre una carpeta o archivo[:línea] en el modo IDE
  geminio <lado>     Duplica el panel: right, left, up o down
  evanesco           Hace desaparecer el panel
  portus             Abre una pestaña nueva
  accio <lado>       Trae el foco: right, left, up, down, next o prev
  pensieve save [n]  Guarda esta pestaña con todas sus divisiones como espacio «n»
  pensieve <n>       Abre el espacio «n» (o va a él si ya está abierto)
  pensieve close [n] Cierra el espacio «n» (por defecto, el de esta pestaña)
  pensieve list      Lista los espacios · pensieve forget <n> borra uno
  colovaria [tema]   Cambia el tema de colores (sin argumento, los lista) · colovaria off lo quita
  scourgify [args]   Abre la interfaz de Mac Cleaner (mac-cleaner-ui) en este panel
  diagnosticum       Revisa que todo esté en orden; --fix repara (muggle: term doctor)
  episkey            Actualiza las herramientas que PotterDeck gestiona, como Fresh (muggle: term doctor --update)
  legilimens <cmd>   Consulta a PotterDeck por la Varita: hello, tabs, panes, pane (muggle: term api)
  reparo             Abre config.toml para ajustar fuente, colores y atajos
  revelio            Revela errores ocultos en config.toml (valida el archivo)
  hechizos           Muestra este grimorio

Versión muggle: term open <ruta> · term split <lado> · term close · term tab new
               term focus <lado> · term theme [tema|off] · term clean · term layout save|open|close|list|delete · term config [path|check|default] · term help
";

pub fn invoked_as_command() -> bool {
    command_name().is_some_and(|name| COMMANDS.iter().any(|command| name == *command))
}

fn command_name() -> Option<OsString> {
    Path::new(&env::args_os().next()?)
        .file_name()
        .map(OsStr::to_owned)
}

/// Versión de `Cargo.toml`; el `Info.plist` de la app lleva la misma.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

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
        ("term", ["version" | "--version"]) => {
            println!("potterdeck {VERSION}");
            Ok(())
        }
        ("diagnosticum", rest) | ("term", ["doctor", rest @ ..]) => crate::doctor::run(rest),
        ("legilimens", rest) | ("term", ["api", rest @ ..]) => api(rest),
        ("episkey", []) => crate::doctor::run(&["--update"]),
        ("episkey", _) => Err("Episkey no lleva argumentos: actualiza las herramientas (como doctor --update).".into()),
        ("term", ["update", rest @ ..]) => crate::update::run(rest),
        ("revelio", []) => config_command(&["check"]),
        ("reparo", rest) | ("term", ["config", rest @ ..]) => config_command(rest),
        ("alohamora", [_]) => open_path(&args[0]),
        ("alohamora", []) => Err("Alohomora necesita una puerta que abrir: alohamora <ruta>".into()),
        ("term", ["open", _]) => open_path(&args[1]),
        ("geminio", [side]) | ("term", ["split", side]) => {
            let direction = Direction::parse(side).ok_or_else(|| {
                format!("Geminio no entiende «{side}»: usa {}.", Direction::OPTIONS)
            })?;
            cast(Command::Split(direction), &format!("¡Geminio! Duplicando el panel hacia {}…", direction.name()))
        }
        ("geminio", _) => Err(format!("Geminio necesita un lado: geminio <{}>", Direction::OPTIONS.replace(", ", "|"))),
        ("evanesco", []) | ("term", ["close"]) => {
            cast(Command::Close, "¡Evanesco! Este panel desaparece…")
        }
        ("portus", []) | ("term", ["tab", "new"]) => {
            cast(Command::NewTab, "¡Portus! Te llevo a una pestaña nueva…")
        }
        ("accio", [side]) | ("term", ["focus", side]) => {
            let focus = match *side {
                "next" => Focus::Next,
                "prev" => Focus::Previous,
                side => Focus::Toward(Direction::parse(side).ok_or_else(|| {
                    format!("Accio no entiende «{side}»: usa {}, next o prev.", Direction::OPTIONS)
                })?),
            };
            send_command(Command::Focus(focus))
        }
        ("pensieve", []) | ("pensieve", ["list"]) | ("term", ["layout", "list"]) => list_spaces(),
        ("pensieve", ["forget", name]) | ("term", ["layout", "delete", name]) => {
            layout::forget_space(name)?;
            println!("El recuerdo «{name}» se borró del Pensadero.");
            Ok(())
        }
        ("pensieve", ["save", rest @ ..]) | ("term", ["layout", "save", rest @ ..]) if rest.len() <= 1 => {
            let name = named(rest.first())?;
            cast(Command::Space(Space::Save(name)), "Guardando la pestaña en el Pensadero…")
        }
        ("pensieve", ["close", rest @ ..]) | ("term", ["layout", "close", rest @ ..]) if rest.len() <= 1 => {
            let name = named(rest.first())?;
            cast(Command::Space(Space::Close(name)), "El recuerdo se desvanece…")
        }
        ("pensieve", [name]) | ("term", ["layout", "open", name]) => {
            layout::check_space_name(name)?;
            cast(
                Command::Space(Space::Open((*name).to_owned())),
                &format!("Sumergiéndote en el recuerdo «{name}»…"),
            )
        }
        ("scourgify", rest) | ("term", ["clean", rest @ ..]) => scourgify(rest),
        ("colovaria", []) | ("term", ["theme"]) => list_themes(),
        ("colovaria", [name]) | ("term", ["theme", name]) => set_theme(name),
        ("accio", _) => Err("Accio necesita un lado: accio <right|left|up|down|next|prev>".into()),
        _ => Err(USAGE.into()),
    }
}

/// Replaces this process with Mac Cleaner's terminal UI, which then owns the pane until it quits.
fn scourgify(args: &[&str]) -> Result<(), String> {
    use std::os::unix::process::CommandExt;

    const PROGRAM: &str = "mac-cleaner-ui";
    let fallback = env::var_os("HOME").map(|home| Path::new(&home).join(".local/bin").join(PROGRAM));
    let program = env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| env::split_paths(&paths).collect::<Vec<_>>())
        .map(|dir| dir.join(PROGRAM))
        .chain(fallback)
        .find(|path| path.is_file())
        .ok_or("Scourgify no encuentra mac-cleaner-ui: instálalo (improve-my-mac) y deja el enlace en ~/.local/bin.")?;
    println!("¡Scourgify! Limpiando…");
    let error = std::process::Command::new(&program).args(args).exec();
    Err(format!("Scourgify no pudo abrir {}: {error}", program.display()))
}

fn list_themes() -> Result<(), String> {
    let active = config::load().0.theme;
    println!("Colovaria · colores del Gran Comedor:");
    for theme in &config::THEMES {
        let mark = if active.as_deref() == Some(theme.name) { "●" } else { " " };
        println!("  {mark} {:<11} {}", theme.name, theme.title);
    }
    println!("Cambia con `colovaria <tema>`; `colovaria off` vuelve a tus colores.");
    Ok(())
}

fn set_theme(name: &str) -> Result<(), String> {
    let chosen = if matches!(name, "off" | "ninguno") {
        None
    } else {
        Some(config::find_theme(name).ok_or_else(|| {
            let names: Vec<_> = config::THEMES.iter().map(|theme| theme.name).collect();
            format!("Colovaria no conoce «{name}»: usa {} u off.", names.join(", "))
        })?)
    };
    config::save_theme(chosen.map(|theme| theme.name)).map_err(|error| error.to_string())?;
    match chosen {
        Some(theme) => println!("¡Colovaria! Los colores de {} cubren la terminal…", theme.title),
        None => println!("¡Finite! Vuelven tus colores de config.toml…"),
    }
    Ok(())
}

fn open_path(argument: &OsStr) -> Result<(), String> {
    let cwd = env::current_dir().map_err(|error| error.to_string())?;
    let target = resolve(&cwd, argument).map_err(|error| error.to_string())?;
    println!("¡Alohomora! Abriendo {}…", argument.to_string_lossy());
    open_in_deck(target)
}

/// Sends one Wand line to the window behind `socket` and returns its JSON reply.
pub fn wand_send(socket: &Path, pane: u64, line: &[u8]) -> Result<String, String> {
    control::send_wand(socket, pane, line)
}

fn open_in_deck(target: OpenTarget) -> Result<(), String> {
    let (socket, pane) = deck()?;
    send(&socket, Request::Open(OpenRequest { pane, target }))
}

fn send_command(command: Command) -> Result<(), String> {
    let (socket, pane) = deck()?;
    send(&socket, Request::Command { pane, command })
}

/// Announces the spell only once we know it can reach a window.
fn cast(command: Command, announcement: &str) -> Result<(), String> {
    deck()?;
    println!("{announcement}");
    send_command(command)
}

fn named(word: Option<&&str>) -> Result<Option<String>, String> {
    word.map(|name| layout::check_space_name(name).map(|()| (*name).to_owned())).transpose()
}

fn list_spaces() -> Result<(), String> {
    let names = layout::list_spaces();
    if names.is_empty() {
        println!("El Pensadero está vacío, muggle. Guarda uno con `pensieve save <nombre>`.");
    } else {
        println!("Recuerdos en el Pensadero:");
        for name in names {
            println!("  {name}");
        }
    }
    Ok(())
}

/// The window socket and the panel this shell lives in.
/// Una petición de la Varita (spec 017): imprime la respuesta JSON y falla si `ok` es false.
fn api(words: &[&str]) -> Result<(), String> {
    let line = match words {
        [] => return Err("Uso: legilimens <comando> [clave=valor …] (o un JSON entre comillas); `legilimens hello` lista los comandos".into()),
        [raw] if raw.starts_with('{') => (*raw).to_owned(),
        [cmd, rest @ ..] => crate::wand::request_line(cmd, rest)?,
    };
    let (socket, pane) = deck()?;
    let reply = wand_send(&socket, pane, line.as_bytes())?;
    println!("{reply}");
    let parsed = crate::wand::json::parse(&reply).map_err(|error| format!("respuesta ilegible: {error}"))?;
    match parsed.get("ok") {
        Some(crate::wand::json::Json::Bool(true)) => Ok(()),
        _ => Err(parsed.get("error").and_then(|error| error.text()).unwrap_or("la petición falló").to_owned()),
    }
}

fn deck() -> Result<(std::path::PathBuf, u64), String> {
    let pane = env::var(PANE_ENV)
        .ok()
        .and_then(|id| id.parse().ok())
        .ok_or("Este hechizo solo funciona dentro de un panel de PotterDeck, muggle.")?;
    let socket = env::var_os(SOCKET_ENV).ok_or("PotterDeck no está disponible.")?;
    Ok((Path::new(&socket).to_owned(), pane))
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
