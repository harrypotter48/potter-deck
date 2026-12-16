//! What each pane knows about the command its shell is running, from the shell's own marks.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::marks::Mark;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finished {
    pub command: String,
    pub code: Option<i32>,
    pub duration: Duration,
}

type Hook = Arc<dyn Fn(Finished) + Send + Sync>;

#[derive(Default)]
pub struct Commands {
    running: Mutex<Option<(Instant, String)>>,
    last: Mutex<Option<Finished>>,
    hook: Mutex<Option<Hook>>,
}

impl Commands {
    pub fn apply(&self, mark: Mark) {
        match mark {
            Mark::PromptStart => {}
            Mark::OutputStart(command) => {
                *self.running.lock().unwrap() = Some((Instant::now(), command));
            }
            Mark::CommandEnd(code) => {
                // An end with no start (the first prompt of a shell) tells nothing.
                let Some((start, command)) = self.running.lock().unwrap().take() else {
                    return;
                };
                let finished = Finished {
                    command,
                    code,
                    duration: start.elapsed(),
                };
                *self.last.lock().unwrap() = Some(finished.clone());
                let hook = self.hook.lock().unwrap().clone();
                if let Some(hook) = hook {
                    hook(finished);
                }
            }
        }
    }

    /// The command text while one is running.
    pub fn running(&self) -> Option<String> {
        self.running.lock().unwrap().as_ref().map(|(_, text)| text.clone())
    }

    pub fn last(&self) -> Option<Finished> {
        self.last.lock().unwrap().clone()
    }

    /// Called once, from the engine's thread, every time a command ends.
    pub fn on_finish(&self, hook: impl Fn(Finished) + Send + Sync + 'static) {
        *self.hook.lock().unwrap() = Some(Arc::new(hook));
    }
}
