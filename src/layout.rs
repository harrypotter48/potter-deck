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
            tabs.push(Tab { label, root: read_node(&mut lines, 0)? });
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
