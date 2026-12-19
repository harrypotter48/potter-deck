//! Bridge local CLI requests onto the AppKit main thread.
use potterdeck::term::{Control, Request};
use std::collections::HashMap;
use std::io;
use std::rc::Rc;
use std::time::Duration;

thread_local! {
    static CONTROL: std::cell::RefCell<std::rc::Weak<Control>> = Default::default();
}

pub(super) fn attach() -> io::Result<Rc<Control>> {
    let control = Rc::new(Control::new(&std::env::current_exe()?, |request| {
        let (reply, response) = std::sync::mpsc::sync_channel(1);
        dispatch2::DispatchQueue::main().exec_async(move || {
            let _ = reply.send(match request {
                Request::Open(request) => crate::ide::open(request).map(|()| String::new()),
                Request::Command { pane, command } => super::commands::run(pane, command).map(|()| String::new()),
                Request::Wand { pane, line } => Ok(potterdeck::wand::handle(&line, pane, &super::wand::AppWindow)),
            });
        });
        response
            .recv_timeout(Duration::from_secs(4))
            .map_err(|_| "La ventana de PotterDeck no respondió.".to_owned())?
    })?);
    CONTROL.with(|state| *state.borrow_mut() = Rc::downgrade(&control));
    Ok(control)
}

pub(super) fn stop() {
    CONTROL.with(|control| {
        if let Some(control) = control.borrow().upgrade() {
            control.stop();
        }
    });
}

pub(crate) fn shell_env(pane: u64) -> io::Result<HashMap<String, String>> {
    CONTROL.with(|state| {
        let control = state
            .borrow()
            .upgrade()
            .ok_or_else(|| io::Error::other("El canal de PotterDeck no está disponible."))?;
        Ok(control.shell_env(pane)?.into_iter().collect())
    })
}
