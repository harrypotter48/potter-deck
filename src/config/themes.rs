//! Named color themes. A theme replaces `[colors]` and the border color as a whole.
use alacritty_terminal::vte::ansi::Rgb;

pub struct Theme {
    /// What goes in `[theme] name`.
    pub name: &'static str,
    /// What the palette shows.
    pub title: &'static str,
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Rgb,
    pub selection: Rgb,
    pub border: Rgb,
    pub ansi: [Rgb; 16],
}

const fn hex(value: u32) -> Rgb {
    Rgb { r: (value >> 16) as u8, g: (value >> 8) as u8, b: value as u8 }
}

const fn palette(colors: [u32; 16]) -> [Rgb; 16] {
    let mut out = [hex(0); 16];
    let mut index = 0;
    while index < 16 {
        out[index] = hex(colors[index]);
        index += 1;
    }
    out
}

pub const THEMES: [Theme; 6] = [
    Theme {
        name: "gryffindor",
        title: "Gryffindor",
        foreground: hex(0xf2e8d5),
        background: hex(0x1a1011),
        cursor: hex(0xe3b341),
        selection: hex(0x5c1f26),
        border: hex(0xe3b341),
        ansi: palette([
            0x241517, 0xe05252, 0x9cc26f, 0xe3b341, 0x6f94d6, 0xc678b4, 0x6fc2b8, 0xd9cdb8, 0x7a5f5f,
            0xff7a7a, 0xb8dc8a, 0xffd36b, 0x8fb0f2, 0xe094cb, 0x8fdcd2, 0xf7efe0,
        ]),
    },
    Theme {
        name: "slytherin",
        title: "Slytherin",
        foreground: hex(0xdce8df),
        background: hex(0x0e1913),
        cursor: hex(0x4cc38a),
        selection: hex(0x1d4b36),
        border: hex(0x2e9d6a),
        ansi: palette([
            0x14221a, 0xe06c75, 0x4cc38a, 0xd8c26a, 0x6aa3d8, 0xa98ad6, 0x5fcfc0, 0xc9d6cd, 0x5d7366,
            0xff8a92, 0x7de0ae, 0xf0dc8a, 0x8bbdee, 0xc3a8ec, 0x86e6d9, 0xeef5f0,
        ]),
    },
    Theme {
        name: "ravenclaw",
        title: "Ravenclaw",
        foreground: hex(0xdde4f4),
        background: hex(0x0d1423),
        cursor: hex(0x7aa7ff),
        selection: hex(0x24396b),
        border: hex(0xc08a4b),
        ansi: palette([
            0x131c2e, 0xe5727b, 0x8fc97d, 0xd9b36b, 0x6f9cf5, 0xb08cf0, 0x6cc6d6, 0xcdd6ea, 0x5a688a,
            0xff8f98, 0xa9e098, 0xefca86, 0x8db6ff, 0xc9a9f8, 0x8fdde9, 0xf1f5fd,
        ]),
    },
    Theme {
        name: "hufflepuff",
        title: "Hufflepuff",
        foreground: hex(0xf2ead0),
        background: hex(0x1b180e),
        cursor: hex(0xf2c230),
        selection: hex(0x5a4811),
        border: hex(0xf2c230),
        ansi: palette([
            0x26220f, 0xe0705a, 0xa8c46a, 0xf2c230, 0x7fa0d0, 0xc08ec0, 0x7cc4b0, 0xd8cfae, 0x786f4a,
            0xf48c78, 0xc2dc86, 0xffd95a, 0x9bb9e2, 0xd7a8d7, 0x9ad9c6, 0xf8f3e0,
        ]),
    },
    Theme {
        name: "azkaban",
        title: "Azkaban",
        foreground: hex(0xb7bac2),
        background: hex(0x0f1013),
        cursor: hex(0x9aa0ab),
        selection: hex(0x2d313a),
        border: hex(0x5b6270),
        ansi: palette([
            0x16181c, 0xb06a6f, 0x7f9a82, 0xa89b72, 0x6f86a6, 0x8f7fa6, 0x6f9a9a, 0xb7bac2, 0x4a4f59,
            0xc98388, 0x9ab59d, 0xc2b58b, 0x8aa0c0, 0xa999c0, 0x8ab4b4, 0xdfe2e8,
        ]),
    },
    Theme {
        name: "patronus",
        title: "Patronus (claro)",
        foreground: hex(0x1f2a37),
        background: hex(0xf5f8fc),
        cursor: hex(0x2b7de9),
        selection: hex(0xcfe1f8),
        border: hex(0x2b7de9),
        ansi: palette([
            0x2b3440, 0xc8363f, 0x2f8a4a, 0x9a6b0a, 0x2762c9, 0x8a3fc0, 0x14808f, 0xc9d1dc, 0x6b7787,
            0xe0505a, 0x2f9c52, 0xb88213, 0x3f7be0, 0xa45ad8, 0x1f94a6, 0xeef2f7,
        ]),
    },
];

pub fn find(name: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|theme| theme.name == name.trim().to_lowercase())
}

/// `text` with `[theme] name` set to `name`, or removed when it is `None`. Everything else stays as is.
pub fn with_theme(text: &str, name: Option<&str>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut in_theme = false;
    let mut header = None;
    let mut done = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_theme = trimmed.split('#').next().unwrap_or("").trim() == "[theme]";
            if in_theme {
                header = Some(out.len());
            }
        } else if in_theme && trimmed.split('=').next().is_some_and(|key| key.trim() == "name") && trimmed.contains('=') {
            if let Some(name) = name.filter(|_| !done) {
                out.push(format!("name = \"{name}\""));
            }
            done = true;
            continue;
        }
        out.push(line.to_owned());
    }
    if let (Some(name), false) = (name, done) {
        match header {
            Some(at) => out.insert(at + 1, format!("name = \"{name}\"")),
            None => {
                if out.last().is_some_and(|last| !last.trim().is_empty()) {
                    out.push(String::new());
                }
                out.push("[theme]".to_owned());
                out.push(format!("name = \"{name}\""));
            }
        }
    }
    out.join("\n") + "\n"
}
