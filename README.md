# PotterDeck

A native macOS terminal written in Rust. It uses the [`alacritty_terminal`](https://github.com/alacritty/alacritty) engine and AppKit for the window: tabs, splits, an IDE mode with [Fresh](https://github.com/sinelaw/fresh), a command palette, notifications when a long command finishes, themes, and "spells" to control it from the shell.

> Status: personal project under active development. macOS only (tested on Apple Silicon), no warranty. The app's own messages and spell names are currently in Spanish and Harry Potter themed.

## Features

- **Tabs and splits**, each pane an independent `zsh`, restored when you reopen the app.
- **IDE mode:** `alohamora <path>` opens a folder or file in Fresh inside the pane, and `⌘⇧E` returns to the splits without losing any process.
- **Command palette** (`⌘⇧P`): actions, tabs, saved workspaces and themes.
- **Command-finished alerts:** when a long command ends in a pane you are not looking at, you get a macOS notification and a 🟢/🔴 mark on its tab.
- **Links:** `⌘`+click opens `http(s)` and OSC 8 links; they are shown in italics and underlined while `⌘` is held.
- **Named themes** (Gryffindor, Slytherin, Ravenclaw, Hufflepuff, Azkaban and Patronus), window transparency and blur.
- **Kitty keyboard protocol** (`Shift+Enter` and modified keys) for modern terminal programs.
- **Spells:** shell commands that control PotterDeck through a private Unix socket.

## Install

Requirements: macOS 13 or later and [Rust](https://rustup.rs). For now it is installed from source; published releases arrive with [spec 014](specs/changes/014-releases-update/spec.md).

```sh
git clone https://github.com/harrypotter48/potter-deck.git
cd potter-deck
./scripts/install-local.sh
```

This creates `~/Applications/PotterDeck.app` (open it with Spotlight, Raycast or Alfred) and a `potterdeck` command in `~/.local/bin`. Run the script again to update. The signature is ad-hoc: the app is not notarized.

## Spells

They are linked into the `PATH` of every shell PotterDeck opens. `hechizos` prints the full grimoire.

| Spell | What it does |
|---|---|
| `alohamora <path>` | Open a folder or `file[:line]` in IDE mode |
| `geminio <side>` | Duplicate the pane: `right`, `left`, `up` or `down` |
| `evanesco` | Close the pane |
| `portus` | Open a new tab |
| `accio <side>` | Move focus: `right`, `left`, `up`, `down`, `next` or `prev` |
| `pensieve save\|<n>\|close\|list\|forget` | Save, open and manage workspaces (tabs with their splits) |
| `colovaria [theme\|off]` | List or change the color theme |
| `scourgify` | Open the [Mac Cleaner](#external-tools) interface |
| `reparo` / `revelio` | Open `config.toml` / validate it |
| `diagnosticum [--fix]` / `episkey` | Check that everything is in order (and repair it) / update the managed tools |
| `legilimens <cmd>` | Ask PotterDeck about its tabs and panes: the [Wand protocol](docs/wand-protocol.md) |

Each has a plain "muggle" form under `term` (for example `term split right`).

## Shortcuts

| Shortcut | Action |
|---|---|
| `⌘T` · `⌘W` | New tab · close pane |
| `⌘D` · `⌘⇧D` | Split right · split down |
| `⌘]` · `⌘[` | Next pane · previous pane |
| `⌘1`…`⌘9` | Go to tab (`⌘9` is the last one) |
| `⌘⇧R` | Rename tab |
| `⌘⇧E` | Return from IDE mode to the splits |
| `⌘⇧P` | Command palette |
| `⌘`+click | Open the link under the mouse |

All of them except `⌘C`, `⌘V`, `⌘Q` and `⌘1`…`⌘9` can be changed under `[keys]`.

## Configuration

`~/Library/Application Support/PotterDeck/config.toml` (`reparo` opens it). It reloads when saved. Sections: `[font]`, `[colors]`, `[theme]`, `[border]`, `[window]` (opacity and blur), `[terminal]` (`scrollback`, `command_marks`), `[notifications]`, `[session]`, `[calendar]` and `[keys]`. `revelio` validates the file and reports each error with its line.

### Calendar bar (the Weasley clock)

A status bar with your next event, read from the macOS calendar (every account in Calendar.app: iCloud, Google, Exchange…). It is read-only, sends nothing anywhere and is **off by default**:

```toml
[calendar]
enabled = true
calendars = []            # names; empty = all of them
show_declined = false

[calendar.statusbar]
position = "bottom"       # top | bottom
format = "{title} · en {remaining}"   # also {calendar}, {start}, {end}
urgent_at_minutes = 5     # accent color from here on (and while it is running)
hide_when_empty = false
```

macOS only grants the Calendars permission to the packaged **PotterDeck.app**; a bare binary (`cargo run`) cannot ask for it and the bar shows "Calendario sin permiso". `doctor` reports the permission state.

## External tools

- **Fresh** (IDE mode) is GPL-3.0. PotterDeck **does not include it**: it downloads it from its official repository the first time you need it, pinned to a version and verified with SHA-256, and runs it as a separate program.
- **Mac Cleaner** (`scourgify`) is optional and installed separately.

## Development

```sh
cargo build
cargo clippy --all-targets --features native-tests
cargo test --features native-tests
```

The project follows spec-driven development: every change lives in [`specs/`](specs/) (`roadmap.md`, `changes/` and `archive/`), currently written in Spanish. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[Apache-2.0](LICENSE). Third-party licenses are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) and [NOTICE](NOTICE).
