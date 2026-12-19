//! Layout commands sent from a shell to its window (`geminio`, `evanesco`, `portus`, `accio`).
use super::target::OpenRequest;
use crate::layout::valid_space_name;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Right,
    Left,
    Up,
    Down,
}

impl Direction {
    pub const OPTIONS: &'static str = "right, left, up, down";

    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "right" | "derecha" => Some(Self::Right),
            "left" | "izquierda" => Some(Self::Left),
            "up" | "arriba" => Some(Self::Up),
            "down" | "abajo" => Some(Self::Down),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
            Self::Up => "up",
            Self::Down => "down",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Toward(Direction),
    Next,
    Previous,
}

/// `pensieve` actions that need the window; list and forget only touch files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Space {
    Save(Option<String>),
    Open(String),
    Close(Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Split(Direction),
    Close,
    NewTab,
    Focus(Focus),
    Space(Space),
}

impl Command {
    pub fn encode(&self) -> String {
        match self {
            Self::Split(direction) => format!("split {}", direction.name()),
            Self::Close => "close".into(),
            Self::NewTab => "tab".into(),
            Self::Focus(Focus::Toward(direction)) => format!("focus {}", direction.name()),
            Self::Focus(Focus::Next) => "focus next".into(),
            Self::Focus(Focus::Previous) => "focus prev".into(),
            Self::Space(Space::Save(None)) => "space save".into(),
            Self::Space(Space::Save(Some(name))) => format!("space save {name}"),
            Self::Space(Space::Open(name)) => format!("space open {name}"),
            Self::Space(Space::Close(None)) => "space close".into(),
            Self::Space(Space::Close(Some(name))) => format!("space close {name}"),
        }
    }

    pub fn decode(text: &str) -> Option<Self> {
        let mut words = text.split(' ');
        let command = match (words.next()?, words.next()) {
            ("split", Some(direction)) => Self::Split(Direction::parse(direction)?),
            ("close", None) => Self::Close,
            ("tab", None) => Self::NewTab,
            ("focus", Some("next")) => Self::Focus(Focus::Next),
            ("focus", Some("prev")) => Self::Focus(Focus::Previous),
            ("focus", Some(direction)) => Self::Focus(Focus::Toward(Direction::parse(direction)?)),
            ("space", Some(action)) => {
                let name = match words.next() {
                    Some(name) if valid_space_name(name) => Some(name.to_owned()),
                    Some(_) => return None,
                    None => None,
                };
                Self::Space(match (action, name) {
                    ("save", name) => Space::Save(name),
                    ("close", name) => Space::Close(name),
                    ("open", Some(name)) => Space::Open(name),
                    _ => return None,
                })
            }
            _ => return None,
        };
        words.next().is_none().then_some(command)
    }
}

/// What a shell can ask of its window.
pub enum Request {
    Open(OpenRequest),
    Command { pane: u64, command: Command },
    /// One line of the Wand protocol (spec 017); the reply is the JSON answer.
    Wand { pane: u64, line: Vec<u8> },
}

/// Panel frames as `[x, y, width, height]` in window coordinates (y grows upwards).
/// The closest panel that lies toward `direction` and overlaps the panel's own span.
pub fn neighbor(frames: &[[f64; 4]], from: usize, direction: Direction) -> Option<usize> {
    const EPS: f64 = 2.0;
    let [x, y, w, h] = *frames.get(from)?;
    let overlap = |a0: f64, a1: f64, b0: f64, b1: f64| a1.min(b1) - a0.max(b0) > EPS;
    frames
        .iter()
        .enumerate()
        .filter(|&(index, _)| index != from)
        .filter_map(|(index, &[cx, cy, cw, ch])| {
            let (gap, across) = match direction {
                Direction::Right if cx >= x + w - EPS && overlap(y, y + h, cy, cy + ch) => {
                    (cx - (x + w), (cy + ch / 2.0 - (y + h / 2.0)).abs())
                }
                Direction::Left if cx + cw <= x + EPS && overlap(y, y + h, cy, cy + ch) => {
                    (x - (cx + cw), (cy + ch / 2.0 - (y + h / 2.0)).abs())
                }
                Direction::Up if cy >= y + h - EPS && overlap(x, x + w, cx, cx + cw) => {
                    (cy - (y + h), (cx + cw / 2.0 - (x + w / 2.0)).abs())
                }
                Direction::Down if cy + ch <= y + EPS && overlap(x, x + w, cx, cx + cw) => {
                    (y - (cy + ch), (cx + cw / 2.0 - (x + w / 2.0)).abs())
                }
                _ => return None,
            };
            Some((index, gap, across))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)))
        .map(|(index, ..)| index)
}
