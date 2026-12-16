//! Saved workspace layout: tabs, split tree and directories, as a small text file.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::app_directory;

const HEADER: &str = "potterdeck-layout 1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Pane(PathBuf),
    /// `vertical` puts the children side by side. `ratio` is the first child's share in thousandths.
    Split {
        vertical: bool,
        ratio: u16,
        first: Box<Node>,
        second: Box<Node>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub label: String,
    /// The named workspace (`pensieve`) this tab belongs to, if any.
    pub space: Option<String>,
    pub root: Node,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub selected: usize,
    pub tabs: Vec<Tab>,
}

impl Saved {
    /// A single tab with one pane is what a normal launch gives: nothing worth restoring.
    pub fn is_worth_restoring(&self) -> bool {
        self.tabs.len() > 1 || self.tabs.first().is_some_and(|tab| !matches!(tab.root, Node::Pane(_)))
    }

    pub fn to_text(&self) -> String {
        let mut out = format!("{HEADER}\nselected {}\n", self.selected);
        for tab in &self.tabs {
            out.push_str(&format!("tab {}\n", tab.label.replace('\n', " ")));
            if let Some(space) = tab.space.as_deref().filter(|name| valid_space_name(name)) {
                out.push_str(&format!("space {space}\n"));
            }
            write_node(&tab.root, &mut out);
        }
        out
    }

    /// `None` for anything that is not a complete, valid layout.
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines().peekable();
        if lines.next()? != HEADER {
            return None;
        }
        let selected = lines.next()?.strip_prefix("selected ")?.parse().ok()?;
        let mut tabs = Vec::new();
        while let Some(line) = lines.next() {
            let label = line.strip_prefix("tab ")?.trim().to_owned();
            if label.is_empty() {
                return None;
            }
            let space = match lines.peek().and_then(|line| line.strip_prefix("space ")) {
                Some(name) if valid_space_name(name) => Some(name.to_owned()),
                Some(_) => return None,
                None => None,
            };
            if space.is_some() {
                lines.next();
            }
            tabs.push(Tab { label, space, root: read_node(&mut lines, 0)? });
        }
        (!tabs.is_empty() && selected < tabs.len()).then_some(Self { selected, tabs })
    }
}

fn write_node(node: &Node, out: &mut String) {
    match node {
        Node::Pane(path) => out.push_str(&format!("p {}\n", path.display().to_string().replace('\n', " "))),
        Node::Split { vertical, ratio, first, second } => {
            out.push_str(&format!("{} {ratio}\n", if *vertical { 'v' } else { 'h' }));
            write_node(first, out);
            write_node(second, out);
        }
    }
}

fn read_node<'a>(lines: &mut impl Iterator<Item = &'a str>, depth: usize) -> Option<Node> {
    if depth > 32 {
        return None;
    }
    let line = lines.next()?;
    if let Some(path) = line.strip_prefix("p ") {
        return path.starts_with('/').then(|| Node::Pane(PathBuf::from(path)));
    }
    let (kind, ratio) = line.split_once(' ')?;
    let ratio: u16 = ratio.parse().ok().filter(|ratio| (1..1000).contains(ratio))?;
    let vertical = match kind {
        "v" => true,
        "h" => false,
        _ => return None,
    };
    Some(Node::Split {
        vertical,
        ratio,
        first: Box::new(read_node(lines, depth + 1)?),
        second: Box::new(read_node(lines, depth + 1)?),
    })
}

/// Next to `config.toml`; `POTTERDECK_LAYOUT` overrides it (tests).
pub fn path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("POTTERDECK_LAYOUT").map(PathBuf::from) {
        return Some(path);
    }
    Some(app_directory("XDG_CONFIG_HOME", "Library/Application Support").ok()?.join("layout.txt"))
}

pub fn load() -> Option<Saved> {
    Saved::parse(&fs::read_to_string(path()?).ok()?)
}

/// Writes through a temporary file so a crash never leaves half a layout.
pub fn save(saved: &Saved) -> io::Result<()> {
    let path = path().ok_or_else(|| io::Error::other("sin directorio de configuración"))?;
    write_atomic(&path, &saved.to_text())
}

pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("txt.tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

/// Words that are `pensieve` subcommands cannot name a workspace.
const RESERVED: [&str; 4] = ["save", "list", "close", "forget"];

/// Letters, digits, `-` and `_`, up to 40, so a name can never leave `workspaces/`.
pub fn valid_space_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && !RESERVED.contains(&name)
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn spaces_directory() -> Option<PathBuf> {
    Some(path()?.parent()?.join("workspaces"))
}

pub fn check_space_name(name: &str) -> Result<(), String> {
    if valid_space_name(name) {
        return Ok(());
    }
    Err(format!(
        "«{name}» no sirve de nombre: usa letras, números, - o _ (hasta 40) y evita save, list, close y forget."
    ))
}

fn space_path(name: &str) -> Result<PathBuf, String> {
    check_space_name(name)?;
    Ok(spaces_directory().ok_or("No encuentro dónde guardar los espacios.")?.join(format!("{name}.txt")))
}

/// Stores one tab as the workspace `name`. Returns whether it replaced an older one.
pub fn save_space(name: &str, tab: &Tab) -> Result<bool, String> {
    let path = space_path(name)?;
    let replaced = path.exists();
    let tab = Tab { space: Some(name.to_owned()), ..tab.clone() };
    let saved = Saved { selected: 0, tabs: vec![tab] };
    write_atomic(&path, &saved.to_text()).map_err(|error| error.to_string())?;
    Ok(replaced)
}

pub fn load_space(name: &str) -> Result<Tab, String> {
    let path = space_path(name)?;
    let text = fs::read_to_string(&path).map_err(|_| format!("No existe el espacio «{name}». Mira `pensieve list`."))?;
    match Saved::parse(&text) {
        Some(Saved { mut tabs, .. }) if tabs.len() == 1 => {
            let mut tab = tabs.remove(0);
            tab.space = Some(name.to_owned());
            Ok(tab)
        }
        _ => Err(format!("El espacio «{name}» está dañado: {}", path.display())),
    }
}

/// Saved workspace names, sorted.
pub fn list_spaces() -> Vec<String> {
    let Some(directory) = spaces_directory() else { return Vec::new() };
    let mut names: Vec<String> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            (path.extension()? == "txt").then_some(path)?.file_stem()?.to_str().map(str::to_owned)
        })
        .filter(|name| valid_space_name(name))
        .collect();
    names.sort();
    names
}

pub fn forget_space(name: &str) -> Result<(), String> {
    fs::remove_file(space_path(name)?).map_err(|_| format!("No existe el espacio «{name}»."))
}
