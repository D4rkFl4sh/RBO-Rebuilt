//! Session-scoped diagnostic output. The game enqueues owned records and the
//! worker writes them to the same stderr stream used by the launcher.
#![forbid(unsafe_code)]

use std::{
    fmt,
    io::{self, BufWriter, Write},
    sync::{
        mpsc::{self, Receiver, Sender},
        Mutex,
    },
    thread::{self, JoinHandle},
};

static ACTIVE: Mutex<Option<Sender<Vec<u8>>>> = Mutex::new(None);

#[must_use = "keep the diagnostic worker alive until the session stops"]
pub struct SessionLog {
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl SessionLog {
    pub fn start() -> Self {
        let mut active = ACTIVE.lock().unwrap_or_else(|err| err.into_inner());
        if active.is_some() {
            return Self { worker: None };
        }
        let (sender, receiver) = mpsc::channel();
        match thread::Builder::new()
            .name("rbo-diagnostics".into())
            .spawn(move || drain(receiver, io::stderr()))
        {
            Ok(worker) => {
                *active = Some(sender);
                Self { worker: Some(worker) }
            }
            Err(error) => {
                let _ = writeln!(io::stderr(), "RBO_DIAGNOSTIC writer_start_failed={error}");
                Self { worker: None }
            }
        }
    }
}

impl Drop for SessionLog {
    fn drop(&mut self) {
        let Some(worker) = self.worker.take() else {
            return;
        };
        // Disconnect only after the final metrics have been queued. Joining
        // lets the worker consume the remaining records before the game exits.
        ACTIVE.lock().unwrap_or_else(|err| err.into_inner()).take();
        match worker.join() {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                let _ = writeln!(io::stderr(), "RBO_DIAGNOSTIC writer_io_error={error}");
            }
            Err(_) => {
                let _ = writeln!(io::stderr(), "RBO_DIAGNOSTIC writer_panicked");
            }
        }
    }
}

pub fn line(args: fmt::Arguments<'_>) {
    let mut message = fmt::format(args);
    message.push('\n');
    write(message.into_bytes());
}

pub fn write(bytes: Vec<u8>) {
    let bytes = {
        let active = ACTIVE.lock().unwrap_or_else(|err| err.into_inner());
        match active.as_ref() {
            Some(sender) => match sender.send(bytes) {
                Ok(()) => return,
                Err(error) => error.0,
            },
            None => bytes,
        }
    };
    // Also preserves diagnostics for probes that do not start a live session.
    let _ = io::stderr().lock().write_all(&bytes);
}

fn drain(receiver: Receiver<Vec<u8>>, output: impl Write) -> io::Result<()> {
    let mut output = BufWriter::new(output);
    let mut result = Ok(());
    for first in &receiver {
        if let Err(error) = output.write_all(&first) {
            result = Err(error);
        }
        for record in receiver.try_iter().take(63) {
            if let Err(error) = output.write_all(&record) {
                result = Err(error);
            }
        }
        if let Err(error) = output.flush() {
            result = Err(error);
        }
    }
    result
}
