use std::borrow::Cow;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg, State};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{self, Term, TermMode};
use alacritty_terminal::tty;

mod command;
mod cwd;
mod palette;
mod pty;
pub mod zsh;

pub use command::{Commands, Finished};
pub use cwd::process_directory;
pub use palette::palette_color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub columns: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

impl Size {
    fn window(self) -> WindowSize {
        WindowSize {
            num_cols: self.columns,
            num_lines: self.rows,
            cell_width: self.cell_width,
            cell_height: self.cell_height,
        }
    }
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.rows)
    }

    fn columns(&self) -> usize {
        usize::from(self.columns)
    }
}

struct Notifications {
    redraw: Box<dyn Fn() + Send + Sync>,
    alive: AtomicBool,
    channel: OnceLock<EventLoopSender>,
    size: Mutex<Size>,
}

#[derive(Clone)]
pub struct TerminalEvents(Arc<Notifications>);

impl EventListener for TerminalEvents {
    fn send_event(&self, event: Event) {
        let send = |text: String| {
            if let Some(channel) = self.0.channel.get() {
                let _ = channel.send(Msg::Input(Cow::Owned(text.into_bytes())));
            }
        };
        match event {
            Event::Wakeup | Event::CursorBlinkingChange => (self.0.redraw)(),
            Event::ChildExit(_) | Event::Exit => {
                self.0.alive.store(false, Ordering::Release);
                (self.0.redraw)();
            }
            Event::PtyWrite(text) => send(text),
            Event::TextAreaSizeRequest(format) => {
                send(format(self.0.size.lock().unwrap().window()));
            }
            Event::ColorRequest(index, format) => send(format(palette_color(index))),
            // Escape sequences from a process have no access to the system pasteboard.
            Event::ClipboardStore(_, _) | Event::ClipboardLoad(_, _) => {}
            _ => {}
        }
    }
}

type Worker = JoinHandle<(EventLoop<pty::MarkedPty, TerminalEvents>, State)>;

pub struct Session {
    pub terminal: Arc<FairMutex<Term<TerminalEvents>>>,
    pub directory: PathBuf,
    pub pid: u32,
    /// The command the shell is running or last ran, read from its OSC 133 marks.
    pub commands: Arc<Commands>,
    events: TerminalEvents,
    worker: Mutex<Option<Worker>>,
}

impl Session {
    pub fn spawn(
        directory: &Path,
        size: Size,
        zdotdir: Option<&Path>,
        redraw: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let env = zdotdir
            .map(|dir| ("ZDOTDIR".into(), dir.to_string_lossy().into_owned()))
            .into_iter()
            .collect();
        Self::spawn_program(directory, size, login_shell(), env, redraw)
    }

    pub fn spawn_program(
        directory: &Path,
        size: Size,
        shell: tty::Shell,
        env: HashMap<String, String>,
        redraw: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let directory = directory.canonicalize()?;
        if !directory.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a directory",
            ));
        }
        let events = TerminalEvents(Arc::new(Notifications {
            redraw: Box::new(redraw),
            alive: AtomicBool::new(true),
            channel: OnceLock::new(),
            size: Mutex::new(size),
        }));
        let mut options = tty::Options {
            shell: Some(shell),
            working_directory: Some(directory.clone()),
            drain_on_exit: true,
            env: [
                ("TERM".into(), "xterm-256color".into()),
                ("COLORTERM".into(), "truecolor".into()),
                ("TERM_PROGRAM".into(), "PotterDeck".into()),
            ]
            .into(),
        };
        options.env.extend(env);
        let pty = tty::new(&options, size.window(), 0)?;
        let pid = pty.child().id();
        let commands = Arc::new(Commands::default());
        let sink = Arc::clone(&commands);
        let pty = pty::MarkedPty::new(pty, Arc::new(move |mark| sink.apply(mark)))?;
        let config = term_config(crate::config::current().scrollback);
        let terminal = Arc::new(FairMutex::new(Term::new(config, &size, events.clone())));
        let io = EventLoop::new(terminal.clone(), events.clone(), pty, true, false)?;
        let _ = events.0.channel.set(io.channel());
        Ok(Self {
            terminal,
            directory,
            pid,
            commands,
            events,
            worker: Mutex::new(Some(io.spawn())),
        })
    }

    pub fn alive(&self) -> bool {
        self.events.0.alive.load(Ordering::Acquire)
    }

    pub fn write(&self, bytes: impl Into<Vec<u8>>) -> bool {
        let bytes = bytes.into();
        self.alive() && !bytes.is_empty() && self.send(Msg::Input(Cow::Owned(bytes)))
    }

    pub fn paste(&self, text: &str) -> bool {
        let mode = *self.terminal.lock().mode();
        self.write(paste_bytes(text, mode))
    }

    pub fn resize(&self, size: Size) {
        let mut current = self.events.0.size.lock().unwrap();
        if *current == size {
            return;
        }
        *current = size;
        drop(current);
        self.terminal.lock().resize(size);
        self.send(Msg::Resize(size.window()));
    }

    pub fn focus(&self, focused: bool) {
        let mut term = self.terminal.lock();
        if term.is_focused == focused {
            return;
        }
        term.is_focused = focused;
        let report = term.mode().contains(TermMode::FOCUS_IN_OUT);
        drop(term);
        if report {
            self.write(if focused { b"\x1b[I" } else { b"\x1b[O" }.to_vec());
        }
    }

    /// Where the shell is now (follows `cd`); the starting directory if it cannot be read.
    pub fn current_directory(&self) -> PathBuf {
        process_directory(self.pid).unwrap_or_else(|| self.directory.clone())
    }

    /// Applies a new history length to a running session.
    pub fn set_scrollback(&self, lines: usize) {
        self.terminal.lock().set_options(term_config(lines));
    }

    /// Gives the keyboard back to the shell: when the shell is the foreground process again
    /// (the program that asked for Kitty modes ended or died), drops every pushed mode.
    pub fn reset_keyboard_if_shell_foreground(&self) {
        let mut term = self.terminal.lock();
        if crate::kitty::active(*term.mode()) && cwd::shell_is_foreground(self.pid) {
            alacritty_terminal::vte::ansi::Handler::pop_keyboard_modes(&mut *term, u16::MAX);
        }
    }

    pub fn scroll(&self, lines: i32) {
        self.terminal.lock().scroll_display(Scroll::Delta(lines));
    }

    pub fn select(&self, viewport: Point<usize>, side: Side, kind: Option<SelectionType>) {
        let mut terminal = self.terminal.lock();
        let point = term::viewport_to_point(terminal.grid().display_offset(), viewport);
        if let Some(kind) = kind {
            terminal.selection = Some(Selection::new(kind, point, side));
        } else if let Some(selection) = &mut terminal.selection {
            selection.update(point, side);
        }
    }

    pub fn selection(&self) -> Option<String> {
        self.terminal
            .lock()
            .selection_to_string()
            .filter(|text| !text.is_empty())
    }

    pub fn close(&self) {
        if let Some(worker) = self.worker.lock().unwrap().take() {
            self.events.0.alive.store(false, Ordering::Release);
            self.send(Msg::Shutdown);
            // Dropping the PTY waits for its shell. It must not block AppKit.
            std::thread::spawn(move || drop(worker.join()));
        }
    }

    fn send(&self, message: Msg) -> bool {
        self.events
            .0
            .channel
            .get()
            .is_some_and(|channel| channel.send(message).is_ok())
    }
}

/// Interactive login shell from `config.toml`, `/bin/zsh` by default.
pub fn login_shell() -> tty::Shell {
    tty::Shell::new(
        crate::config::current().shell_path().to_owned(),
        vec!["-il".into()],
    )
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
    }
}

pub fn paste_bytes(text: &str, mode: TermMode) -> Vec<u8> {
    // Discard escape bytes so pasted text cannot close a bracketed paste early.
    let text = text.replace(['\x1b', '\0'], "");
    if text.is_empty() {
        return Vec::new();
    }
    if mode.contains(TermMode::BRACKETED_PASTE) {
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

/// Engine options shared by new and reloaded sessions. Kitty keyboard stays on: it only acts when a program asks for it.
fn term_config(scrollback: usize) -> term::Config {
    term::Config {
        scrolling_history: scrollback,
        kitty_keyboard: true,
        ..term::Config::default()
    }
}
