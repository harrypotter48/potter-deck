//! The engine's pseudo-terminal with a reader that takes the shell's OSC 133 marks out of the stream.
use std::fs::File;
use std::io::{self, Read};
use std::sync::Arc;

use alacritty_terminal::event::{OnResize, WindowSize};
use alacritty_terminal::tty::{self, ChildEvent, EventedPty, EventedReadWrite};
use polling::{Event, PollMode, Poller};

use crate::marks::{Filter, Mark};

pub struct MarkedPty {
    pty: tty::Pty,
    reader: MarkReader,
}

impl MarkedPty {
    pub fn new(mut pty: tty::Pty, sink: Arc<dyn Fn(Mark) + Send + Sync>) -> io::Result<Self> {
        // The duplicate shares the open file, so non-blocking mode and polling keep working.
        let file = pty.reader().try_clone()?;
        Ok(Self {
            pty,
            reader: MarkReader {
                file,
                filter: Filter::new(),
                carry: Vec::new(),
                out: Vec::new(),
                marks: Vec::new(),
                sink,
            },
        })
    }
}

pub struct MarkReader {
    file: File,
    filter: Filter,
    /// Filtered bytes that did not fit in the caller's buffer.
    carry: Vec<u8>,
    out: Vec<u8>,
    marks: Vec<Mark>,
    sink: Arc<dyn Fn(Mark) + Send + Sync>,
}

impl Read for MarkReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if !self.carry.is_empty() {
                let count = self.carry.len().min(buf.len());
                buf[..count].copy_from_slice(&self.carry[..count]);
                self.carry.drain(..count);
                return Ok(count);
            }
            let got = self.file.read(buf)?;
            if got == 0 {
                return Ok(0);
            }
            self.out.clear();
            self.filter.feed(&buf[..got], &mut self.out, &mut self.marks);
            for mark in self.marks.drain(..) {
                (self.sink)(mark);
            }
            // A read that held only marks is read again: the poller may not wake us for data already consumed.
            if self.out.is_empty() {
                continue;
            }
            let count = self.out.len().min(buf.len());
            buf[..count].copy_from_slice(&self.out[..count]);
            self.carry.extend_from_slice(&self.out[count..]);
            return Ok(count);
        }
    }
}

impl EventedReadWrite for MarkedPty {
    type Reader = MarkReader;
    type Writer = <tty::Pty as EventedReadWrite>::Writer;

    unsafe fn register(&mut self, poll: &Arc<Poller>, interest: Event, mode: PollMode) -> io::Result<()> {
        unsafe { self.pty.register(poll, interest, mode) }
    }

    fn reregister(&mut self, poll: &Arc<Poller>, interest: Event, mode: PollMode) -> io::Result<()> {
        self.pty.reregister(poll, interest, mode)
    }

    fn deregister(&mut self, poll: &Arc<Poller>) -> io::Result<()> {
        self.pty.deregister(poll)
    }

    fn reader(&mut self) -> &mut Self::Reader {
        &mut self.reader
    }

    fn writer(&mut self) -> &mut Self::Writer {
        self.pty.writer()
    }
}

impl EventedPty for MarkedPty {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        self.pty.next_child_event()
    }
}

impl OnResize for MarkedPty {
    fn on_resize(&mut self, size: WindowSize) {
        self.pty.on_resize(size);
    }
}
