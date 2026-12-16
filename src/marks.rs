//! Extracts the shell's OSC 133 marks from the byte stream before the engine sees it.
//!
//! The engine drops OSC 133, so the marks are read here and only the rest is passed on.
//! `ESC ] 133 ; A ST` starts a prompt, `C` starts the output (here with the command text after
//! `;`) and `D ; code` ends the command. `ST` is `BEL` or `ESC \`.

const PREFIX: &[u8] = b"\x1b]133;";
const MAX_PAYLOAD: usize = 512;
const BEL: u8 = 0x07;
const ESC: u8 = 0x1b;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    PromptStart,
    /// The command starts running; carries its text.
    OutputStart(String),
    /// The command ended with this exit code, if the shell reported one.
    CommandEnd(Option<i32>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ground,
    /// Matched this many bytes of `PREFIX`.
    Prefix(usize),
    Payload,
    PayloadEsc,
}

#[derive(Debug)]
pub struct Filter {
    state: State,
    /// The prefix already consumed, kept to give it back if the sequence turns out to be another.
    held: Vec<u8>,
    payload: Vec<u8>,
}

impl Default for Filter {
    fn default() -> Self {
        Self::new()
    }
}

impl Filter {
    pub fn new() -> Self {
        Self {
            state: State::Ground,
            held: Vec::new(),
            payload: Vec::new(),
        }
    }

    /// Copies what is not a mark into `out` and appends the marks found to `marks`.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>, marks: &mut Vec<Mark>) {
        for &byte in input {
            self.byte(byte, out, marks);
        }
    }

    fn byte(&mut self, byte: u8, out: &mut Vec<u8>, marks: &mut Vec<Mark>) {
        match self.state {
            State::Ground => {
                if byte == ESC {
                    self.held.push(byte);
                    self.state = State::Prefix(1);
                } else {
                    out.push(byte);
                }
            }
            State::Prefix(matched) => {
                if byte == PREFIX[matched] {
                    self.held.push(byte);
                    self.state = if matched + 1 == PREFIX.len() {
                        self.payload.clear();
                        State::Payload
                    } else {
                        State::Prefix(matched + 1)
                    };
                } else {
                    self.give_back(out);
                    self.byte(byte, out, marks);
                }
            }
            State::Payload => match byte {
                BEL => self.finish(marks),
                ESC => self.state = State::PayloadEsc,
                _ if self.payload.len() >= MAX_PAYLOAD => {
                    self.give_back(out);
                    self.byte(byte, out, marks);
                }
                _ => self.payload.push(byte),
            },
            State::PayloadEsc => {
                if byte == b'\\' {
                    self.finish(marks);
                } else {
                    self.payload.push(ESC);
                    self.give_back(out);
                    self.byte(byte, out, marks);
                }
            }
        }
    }

    /// The bytes held were not a mark after all: pass them on unchanged.
    fn give_back(&mut self, out: &mut Vec<u8>) {
        out.append(&mut self.held);
        out.append(&mut self.payload);
        self.state = State::Ground;
    }

    fn finish(&mut self, marks: &mut Vec<Mark>) {
        let payload = std::mem::take(&mut self.payload);
        self.held.clear();
        self.state = State::Ground;
        let rest = payload.get(1..).unwrap_or_default();
        let rest = rest.strip_prefix(b";").unwrap_or(rest);
        match payload.first() {
            Some(b'A') => marks.push(Mark::PromptStart),
            Some(b'C') => marks.push(Mark::OutputStart(text(rest))),
            Some(b'D') => marks.push(Mark::CommandEnd(
                std::str::from_utf8(rest)
                    .ok()
                    .and_then(|code| code.split(';').next()?.trim().parse().ok()),
            )),
            _ => {}
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect()
}
