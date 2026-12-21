//! User configuration: defaults, validation, `config.toml` location and the live copy.
mod themes;
pub(crate) mod toml;

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::SystemTime;

use alacritty_terminal::vte::ansi::Rgb;
use toml::{Entry, Value};

pub use themes::{THEMES, Theme, find as find_theme, with_theme};

const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

const ANSI: [Rgb; 16] = [
    rgb(25, 29, 36),
    rgb(236, 119, 121),
    rgb(157, 208, 133),
    rgb(233, 192, 125),
    rgb(132, 170, 246),
    rgb(197, 154, 239),
    rgb(126, 201, 208),
    rgb(214, 219, 228),
    rgb(105, 115, 134),
    rgb(255, 145, 147),
    rgb(178, 228, 152),
    rgb(250, 215, 146),
    rgb(158, 192, 255),
    rgb(218, 179, 249),
    rgb(157, 223, 226),
    rgb(244, 247, 251),
];

/// Keyboard actions whose shortcut the user can change.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Action {
    NewTab,
    RenameTab,
    ClosePanel,
    ReturnFromIde,
    SplitRight,
    SplitDown,
    NextPanel,
    PreviousPanel,
    Palette,
}

impl Action {
    pub const ALL: [Action; 9] = [
        Action::NewTab,
        Action::RenameTab,
        Action::ClosePanel,
        Action::ReturnFromIde,
        Action::SplitRight,
        Action::SplitDown,
        Action::NextPanel,
        Action::PreviousPanel,
        Action::Palette,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Action::NewTab => "new_tab",
            Action::RenameTab => "rename_tab",
            Action::ClosePanel => "close_panel",
            Action::ReturnFromIde => "return_from_ide",
            Action::SplitRight => "split_right",
            Action::SplitDown => "split_down",
            Action::NextPanel => "next_panel",
            Action::PreviousPanel => "previous_panel",
            Action::Palette => "palette",
        }
    }

    pub fn default_shortcut(self) -> Shortcut {
        let (key, shift) = match self {
            Action::NewTab => ('t', false),
            Action::RenameTab => ('r', true),
            Action::ClosePanel => ('w', false),
            Action::ReturnFromIde => ('e', true),
            Action::SplitRight => ('d', false),
            Action::SplitDown => ('d', true),
            Action::NextPanel => (']', false),
            Action::PreviousPanel => ('[', false),
            Action::Palette => ('p', true),
        };
        Shortcut {
            key,
            shift,
            option: false,
            control: false,
        }
    }
}

/// A `⌘`-based shortcut. `⌘` is implied so shell keys such as `Ctrl+C` stay untouched.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Shortcut {
    pub key: char,
    pub shift: bool,
    pub option: bool,
    pub control: bool,
}

impl Shortcut {
    pub fn parse(text: &str) -> Result<Self, String> {
        let lower = text.trim().to_lowercase();
        let mut command = false;
        let mut parts: Vec<&str> = lower.split('+').map(str::trim).collect();
        // A literal «+» key is written as «cmd++».
        let key = if lower.ends_with("++") {
            parts.truncate(parts.len().saturating_sub(2));
            Some('+')
        } else {
            parts.pop().and_then(single_key)
        };
        let key = key.ok_or_else(|| format!("«{text}» no termina en una tecla"))?;
        let mut value = Shortcut {
            key,
            shift: false,
            option: false,
            control: false,
        };
        for part in parts {
            match part {
                "cmd" | "command" => command = true,
                "shift" => value.shift = true,
                "opt" | "option" | "alt" => value.option = true,
                "ctrl" | "control" => value.control = true,
                other => return Err(format!("modificador desconocido «{other}» en «{text}»")),
            }
        }
        if !command {
            return Err(format!("«{text}» debe incluir cmd"));
        }
        Ok(value)
    }

    fn is_reserved(self) -> bool {
        let plain = !self.shift && !self.option && !self.control;
        plain && (matches!(self.key, 'c' | 'v' | 'q') || self.is_tab_number())
    }

    /// `⌘1` to `⌘9` always select tabs.
    pub fn is_tab_number(self) -> bool {
        !self.shift && !self.option && !self.control && matches!(self.key, '1'..='9')
    }

    /// The macOS way of writing it, for example `⇧⌘D`.
    pub fn symbols(self) -> String {
        let mut text = String::new();
        for (on, symbol) in [(self.control, '⌃'), (self.option, '⌥'), (self.shift, '⇧')] {
            if on {
                text.push(symbol);
            }
        }
        text.push('⌘');
        text.push(self.key.to_ascii_uppercase());
        text
    }
}

fn single_key(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let key = chars.next()?;
    (chars.next().is_none() && key.is_ascii_graphic()).then_some(key)
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "cmd")?;
        for (on, name) in [
            (self.control, "ctrl"),
            (self.option, "opt"),
            (self.shift, "shift"),
        ] {
            if on {
                write!(f, "+{name}")?;
            }
        }
        write!(f, "+{}", self.key)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub font_family: Option<String>,
    pub font_size: f64,
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Rgb,
    pub selection: Rgb,
    pub ansi: [Rgb; 16],
    pub border_color: Rgb,
    pub border_width: f64,
    /// Named theme in force; it replaces `[colors]` and the border color.
    pub theme: Option<String>,
    /// Opacity of the default background, from 0.2 to 1.0.
    pub window_opacity: f64,
    /// Blur what is behind the window (only visible when `window_opacity < 1`).
    pub window_blur: bool,
    pub scrollback: usize,
    /// Hooks in new `zsh` panes that report where each command starts and ends (OSC 133).
    pub command_marks: bool,
    /// Seconds a command must take before its end is announced when its pane is out of sight; 0 turns it off.
    pub notify_after: u64,
    pub shell: Option<String>,
    /// Save tabs and splits on exit and rebuild them on the next launch.
    pub restore_layout: bool,
    /// What PotterDeck does about new releases (spec 014): remind, install by itself, or nothing.
    pub update_mode: crate::update::Mode,
    /// `[tools.<id>] repo`: where `doctor --fix` rebuilds a tool from.
    pub tool_repos: std::collections::BTreeMap<String, String>,
    /// `[calendar]` y `[calendar.statusbar]` (spec 018).
    pub calendar: crate::calendar::CalendarConfig,
    shortcuts: [Shortcut; 9],
}

impl Default for Config {
    fn default() -> Self {
        Self {
            font_family: None,
            font_size: 13.0,
            foreground: rgb(224, 229, 238),
            background: rgb(22, 26, 33),
            cursor: rgb(143, 206, 255),
            selection: rgb(53, 86, 126),
            ansi: ANSI,
            border_color: rgb(143, 206, 255),
            border_width: 2.0,
            theme: None,
            window_opacity: 1.0,
            window_blur: false,
            scrollback: 20_000,
            command_marks: true,
            notify_after: 10,
            shell: None,
            restore_layout: true,
            update_mode: crate::update::Mode::Remind,
            tool_repos: Default::default(),
            calendar: Default::default(),
            shortcuts: Action::ALL.map(Action::default_shortcut),
        }
    }
}

impl Config {
    pub fn shortcut(&self, action: Action) -> Shortcut {
        let index = Action::ALL.iter().position(|&a| a == action).unwrap_or(0);
        self.shortcuts[index]
    }

    /// Program started in new panes. Falls back to `/bin/zsh`.
    pub fn shell_path(&self) -> &str {
        self.shell.as_deref().unwrap_or("/bin/zsh")
    }
}

/// Interprets `config.toml`. Invalid entries keep their default and add a warning.
pub fn parse(text: &str) -> (Config, Vec<String>) {
    let (entries, mut warnings) = toml::parse(text);
    let mut config = Config::default();
    let mut keys: HashMap<Action, (Shortcut, usize)> = HashMap::new();
    for entry in &entries {
        if let Err(error) = apply(&mut config, &mut keys, entry) {
            warnings.push(format!("línea {}: {error}", entry.line));
        }
    }
    resolve_shortcuts(&mut config, keys, &mut warnings);
    if let Some(theme) = config.theme.as_deref().and_then(find_theme) {
        config.foreground = theme.foreground;
        config.background = theme.background;
        config.cursor = theme.cursor;
        config.selection = theme.selection;
        config.border_color = theme.border;
        config.ansi = theme.ansi;
    }
    if config.window_blur && config.window_opacity >= 1.0 {
        warnings.push("[window] blur no se nota con opacity = 1.0; baja opacity para verlo".into());
    }
    warnings.sort_by_key(|warning| {
        warning
            .strip_prefix("línea ")
            .and_then(|rest| rest.split(':').next())
            .and_then(|number| number.parse::<usize>().ok())
            .unwrap_or(usize::MAX)
    });
    (config, warnings)
}

fn apply(
    config: &mut Config,
    keys: &mut HashMap<Action, (Shortcut, usize)>,
    entry: &Entry,
) -> Result<(), String> {
    let text = |value: &Value| match value {
        Value::Text(text) => Ok(text.clone()),
        _ => Err("se esperaba una cadena entre comillas".to_owned()),
    };
    let number = |value: &Value, low: f64, high: f64| match value {
        Value::Number(n) if (low..=high).contains(n) => Ok(*n),
        Value::Number(_) => Err(format!("el valor debe estar entre {low} y {high}")),
        _ => Err("se esperaba un número".to_owned()),
    };
    let flag = |value: &Value, key: &str| match value {
        Value::Flag(flag) => Ok(*flag),
        _ => Err(format!("{key} debe ser true o false")),
    };
    let color = |value: &Value| parse_color(&text(value)?);
    let value = &entry.value;
    match (entry.section.as_str(), entry.key.as_str()) {
        ("font", "family") => {
            let family = text(value)?;
            config.font_family = Some(family).filter(|family| !family.trim().is_empty());
        }
        ("font", "size") => config.font_size = number(value, 6.0, 72.0)?,
        ("colors", "foreground") => config.foreground = color(value)?,
        ("colors", "background") => config.background = color(value)?,
        ("colors", "cursor") => config.cursor = color(value)?,
        ("colors", "selection") => config.selection = color(value)?,
        ("colors", "ansi") => {
            let Value::List(list) = value else {
                return Err("se esperaba una lista de 16 colores".into());
            };
            if list.len() != 16 {
                return Err(format!("ansi necesita 16 colores y tiene {}", list.len()));
            }
            let mut ansi = ANSI;
            for (slot, item) in ansi.iter_mut().zip(list) {
                *slot = parse_color(item)?;
            }
            config.ansi = ansi;
        }
        ("theme", "name") => {
            let name = text(value)?;
            if find_theme(&name).is_none() {
                let names: Vec<_> = THEMES.iter().map(|theme| theme.name).collect();
                return Err(format!("tema «{name}» desconocido; los hay: {}", names.join(", ")));
            }
            config.theme = Some(name.trim().to_lowercase());
        }
        ("border", "color") => config.border_color = color(value)?,
        ("border", "width") => config.border_width = number(value, 0.0, 10.0)?,
        ("window", "opacity") => config.window_opacity = number(value, 0.2, 1.0)?,
        ("window", "blur") => {
            let Value::Flag(flag) = value else {
                return Err("blur debe ser true o false".into());
            };
            config.window_blur = *flag;
        }
        ("terminal", "scrollback") => {
            let lines = number(value, 0.0, 100_000.0)?;
            if lines.fract() != 0.0 {
                return Err("scrollback debe ser un entero".into());
            }
            config.scrollback = lines as usize;
        }
        ("terminal", "command_marks") => {
            let Value::Flag(flag) = value else {
                return Err("command_marks debe ser true o false".into());
            };
            config.command_marks = *flag;
        }
        ("notifications", "after") => {
            let seconds = number(value, 0.0, 86_400.0)?;
            if seconds.fract() != 0.0 {
                return Err("after debe ser un número entero de segundos".into());
            }
            config.notify_after = seconds as u64;
        }
        ("terminal", "shell") => {
            let path = text(value)?;
            check_shell(&path)?;
            config.shell = Some(path);
        }
        ("session", "restore") => {
            let Value::Flag(flag) = value else {
                return Err("restore debe ser true o false".into());
            };
            config.restore_layout = *flag;
        }
        ("update", "mode") => {
            let mode = text(value)?;
            config.update_mode = crate::update::Mode::parse(&mode)
                .ok_or_else(|| format!("mode «{mode}» desconocido; usa remind, auto u off"))?;
        }
        ("keys", name) => {
            let action = Action::ALL
                .into_iter()
                .find(|action| action.name() == name)
                .ok_or_else(|| format!("acción desconocida «{name}»"))?;
            let shortcut = Shortcut::parse(&text(value)?)?;
            if shortcut.is_reserved() {
                return Err(format!("{shortcut} está reservado para copiar, pegar, salir o ir a una pestaña"));
            }
            keys.insert(action, (shortcut, entry.line));
        }
        ("calendar", "enabled") => config.calendar.enabled = flag(value, "enabled")?,
        ("calendar", "show_declined") => config.calendar.show_declined = flag(value, "show_declined")?,
        ("calendar", "calendars") => {
            let Value::List(list) = value else {
                return Err("calendars debe ser una lista de nombres entre comillas".into());
            };
            config.calendar.calendars = list.clone();
        }
        ("calendar.statusbar", "enabled") => config.calendar.bar.enabled = flag(value, "enabled")?,
        ("calendar.statusbar", "hide_when_empty") => config.calendar.bar.hide_when_empty = flag(value, "hide_when_empty")?,
        ("calendar.statusbar", "format") => config.calendar.bar.format = text(value)?,
        ("calendar.statusbar", "position") => {
            let position = text(value)?;
            config.calendar.bar.position = crate::calendar::Position::parse(&position)
                .ok_or_else(|| format!("position «{position}» desconocida; usa top o bottom"))?;
        }
        ("calendar.statusbar", "urgent_at_minutes") => {
            let minutes = number(value, 0.0, 1440.0).map_err(|error| format!("urgent_at_minutes: {error}"))?;
            if minutes.fract() != 0.0 {
                return Err("urgent_at_minutes debe ser un número entero de minutos".into());
            }
            config.calendar.bar.urgent_at_minutes = minutes as u32;
        }
        (section, "repo") if section.starts_with("tools.") => {
            let path = text(value)?;
            if !path.starts_with('/') {
                return Err("repo debe ser una ruta absoluta".into());
            }
            config.tool_repos.insert(section["tools.".len()..].to_owned(), path);
        }
        (section, key) => {
            return Err(if section.is_empty() {
                format!("«{key}» debe estar dentro de una tabla")
            } else {
                format!("clave desconocida «{section}.{key}»")
            });
        }
    }
    Ok(())
}

fn check_shell(path: &str) -> Result<(), String> {
    if !path.starts_with('/') {
        return Err("shell debe ser una ruta absoluta".into());
    }
    let executable = fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0);
    if executable {
        Ok(())
    } else {
        Err(format!("{path} no existe o no es ejecutable"))
    }
}

fn parse_color(text: &str) -> Result<Rgb, String> {
    let hex = text
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| format!("«{text}» no es un color #rrggbb"))?;
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).unwrap_or(0);
    Ok(rgb(channel(0..2), channel(2..4), channel(4..6)))
}

/// Drops every override that collides with another shortcut, then applies the rest.
fn resolve_shortcuts(
    config: &mut Config,
    mut keys: HashMap<Action, (Shortcut, usize)>,
    warnings: &mut Vec<String>,
) {
    fn final_of(keys: &HashMap<Action, (Shortcut, usize)>, action: Action) -> Shortcut {
        keys.get(&action)
            .map_or_else(|| action.default_shortcut(), |(shortcut, _)| *shortcut)
    }
    loop {
        let clash = Action::ALL.into_iter().find(|&a| {
            keys.contains_key(&a)
                && Action::ALL
                    .into_iter()
                    .any(|b| b != a && final_of(&keys, a) == final_of(&keys, b))
        });
        let Some(action) = clash else { break };
        let (shortcut, line) = keys.remove(&action).unwrap_or((action.default_shortcut(), 0));
        warnings.push(format!(
            "línea {line}: {shortcut} choca con otra acción; {} vuelve a {}",
            action.name(),
            action.default_shortcut()
        ));
    }
    for (index, action) in Action::ALL.into_iter().enumerate() {
        config.shortcuts[index] = keys
            .get(&action)
            .map_or_else(|| action.default_shortcut(), |(shortcut, _)| *shortcut);
    }
}

/// Commented-in defaults written by `term config`. Kept in sync by a test.
pub const TEMPLATE: &str = r##"# PotterDeck · config.toml
# Se aplica al guardar, sin reiniciar. `term config check` valida el archivo.

[font]
# family = "Menlo"
size = 13

[colors]
foreground = "#e0e5ee"
background = "#161a21"
cursor = "#8fceff"
selection = "#35567e"
ansi = [
  "#191d24", "#ec7779", "#9dd085", "#e9c07d",
  "#84aaf6", "#c59aef", "#7ec9d0", "#d6dbe4",
  "#697386", "#ff9193", "#b2e498", "#fad792",
  "#9ec0ff", "#dab3f9", "#9ddfe2", "#f4f7fb",
]

# Tema con nombre (gryffindor, slytherin, ravenclaw, hufflepuff, azkaban, patronus).
# Con tema, sustituye a [colors] y al color de [border]; quita la línea para volver a tus colores.
[theme]
# name = "gryffindor"

[border]
color = "#8fceff"
width = 2

# Transparencia del fondo (0.2 a 1.0) y desenfoque de lo que hay detrás.
[window]
# opacity = 1.0
# blur = false

[terminal]
scrollback = 20000
# command_marks = true   # ganchos de zsh que marcan cada comando; solo afecta a paneles nuevos
# shell = "/bin/zsh"   # solo afecta a paneles nuevos; se inicia con -il

# Aviso cuando termina un comando largo en un panel que no estás mirando (segundos; 0 lo desactiva).
[notifications]
# after = 10

[session]
restore = true   # guarda pestañas y splits al salir y los recupera al abrir sin argumentos

# Versiones nuevas: "remind" avisa una vez por versión, "auto" las instala al reiniciar, "off" no hace nada.
[update]
# mode = "remind"

# Dónde reconstruye `diagnosticum --fix` una herramienta que falta (ruta absoluta a su repositorio).
# [tools.mac-cleaner]
# repo = "/ruta/a/improve-my-mac"

# Calendario del sistema (todas tus cuentas, solo lectura). Necesita el permiso de Calendarios de macOS,
# que solo se concede a PotterDeck.app (no a un binario suelto). La barra es el Reloj de los Weasley.
# [calendar]
# enabled = false
# calendars = []          # nombres; vacío = todos
# show_declined = false
# [calendar.statusbar]
# enabled = true
# position = "bottom"     # top | bottom
# format = "{title} · en {remaining}"   # también {calendar}, {start}, {end}
# urgent_at_minutes = 5
# hide_when_empty = false

# Atajos: «cmd» es obligatorio; añade shift, opt o ctrl. ⌘C, ⌘V, ⌘Q y ⌘1 a ⌘9 están reservados.
[keys]
new_tab = "cmd+t"
rename_tab = "cmd+shift+r"
close_panel = "cmd+w"
return_from_ide = "cmd+shift+e"
split_right = "cmd+d"
split_down = "cmd+shift+d"
next_panel = "cmd+]"
previous_panel = "cmd+["
palette = "cmd+shift+p"
"##;

static LIVE: OnceLock<RwLock<Arc<Config>>> = OnceLock::new();

fn live() -> &'static RwLock<Arc<Config>> {
    LIVE.get_or_init(|| RwLock::new(Arc::new(Config::default())))
}

/// The configuration currently applied to the whole application.
pub fn current() -> Arc<Config> {
    live().read().map_or_else(
        |poisoned| poisoned.into_inner().clone(),
        |config| config.clone(),
    )
}

pub fn set(config: Config) {
    match live().write() {
        Ok(mut slot) => *slot = Arc::new(config),
        Err(poisoned) => *poisoned.into_inner() = Arc::new(config),
    }
}

pub(crate) fn app_directory(variable: &str, mac_subdir: &str) -> io::Result<PathBuf> {
    let dir = env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|home| home.join(mac_subdir))
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "No se encontró el directorio local de PotterDeck.",
            )
        })?;
    Ok(dir.join("PotterDeck"))
}

/// Location of `config.toml`; `POTTERDECK_CONFIG` overrides it.
pub fn path() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("POTTERDECK_CONFIG")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        return Ok(path);
    }
    Ok(app_directory("XDG_CONFIG_HOME", "Library/Application Support")?.join("config.toml"))
}

/// Reads the file. A missing file means defaults; any other failure is a warning.
pub fn load() -> (Config, Vec<String>) {
    let text = match path().and_then(fs::read_to_string) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return (Config::default(), vec![]),
        Err(error) => {
            return (
                Config::default(),
                vec![format!("no se pudo leer config.toml: {error}")],
            );
        }
    };
    parse(&text)
}

/// Last modification time, or `None` while the file does not exist.
pub fn modified() -> Option<SystemTime> {
    fs::metadata(path().ok()?).and_then(|meta| meta.modified()).ok()
}

/// Sets `[theme] name` in `config.toml` (or removes it with `None`); the file watcher applies it.
pub fn save_theme(name: Option<&str>) -> io::Result<()> {
    let path = ensure_default_file()?;
    let text = fs::read_to_string(&path)?;
    fs::write(&path, with_theme(&text, name))
}

/// Creates the default file if absent and never overwrites an existing one.
pub fn ensure_default_file() -> io::Result<PathBuf> {
    let path = path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => file.write_all(TEMPLATE.as_bytes())?,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    Ok(path)
}
