//! An app's commands (projects/be3/guides/adding_an_app.md, "Commands"): the program `be` runs on
//! a block, which is an editor of it that nothing shows. `commands!` names what it runs.

use std::cell::{Cell, RefCell};
use std::io::Read;
use std::rc::Rc;
use std::task::Waker;

use be_sdk_api::ops::{OpError, guest::Pending};

/// What a command was given after the block it runs on, which it takes out one by one: its flags
/// by name, then the rest in order, and at last `finish`, which refuses what nobody took. Flags with
/// a value (`value`) go before the others (`flag`), as a value may be another flag's name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arguments(Vec<String>);

impl Arguments {
    pub fn new(given: Vec<String>) -> Self {
        Self(given)
    }

    /// Whether `name`, such as `--json`, is among them.
    pub fn flag(&mut self, name: &str) -> bool {
        let held = self.0.len();
        self.0.retain(|given| given != name);
        self.0.len() != held
    }

    /// What follows `name`, such as `--body`, if it is among them.
    pub fn value(&mut self, name: &str) -> Result<Option<String>, String> {
        let Some(at) = self.0.iter().position(|given| given == name) else {
            return Ok(None);
        };
        self.0.remove(at);
        match at < self.0.len() {
            true => Ok(Some(self.0.remove(at))),
            false => Err(format!("{name} needs a value")),
        }
    }

    /// The first of those left.
    pub fn next(&mut self) -> Option<String> {
        (!self.0.is_empty()).then(|| self.0.remove(0))
    }

    /// Refuses those left.
    pub fn finish(self) -> Result<(), String> {
        match self.0.first() {
            Some(left) => Err(format!("{left} is not something it takes here")),
            None => Ok(()),
        }
    }
}

/// The text `given` stands for: itself, or what is on standard input for `-`.
pub fn text(given: String) -> Result<String, String> {
    if given != "-" {
        return Ok(given);
    }
    let mut typed = String::new();
    std::io::stdin()
        .read_to_string(&mut typed)
        .map_err(|error| format!("could not read standard input: {error}"))?;
    Ok(typed)
}

/// What an editor sent of what it changes, until its host answered it.
#[derive(Default)]
pub(crate) struct Sending {
    unanswered: Cell<usize>,
    refused: Cell<Option<OpError>>,
    /// Whether it made a change of a block it may not edit, or that it does not hold.
    dropped: Cell<bool>,
    waiting: RefCell<Vec<Waker>>,
}

impl Sending {
    /// Counts `sent` until it is answered, which has `then` run with whether it was taken.
    pub(crate) fn follow(self: &Rc<Self>, sent: Pending<()>, then: impl FnOnce(bool) + 'static) {
        self.unanswered.set(self.unanswered.get() + 1);
        let sending = Rc::clone(self);
        crate::asked::spawn(async move {
            let answer = sent.await;
            then(answer.is_ok());
            if let Err(error) = answer {
                sending.refused.set(Some(error));
            }
            sending.unanswered.set(sending.unanswered.get() - 1);
            sending.tell();
        });
    }

    /// A change was made that nobody takes.
    pub(crate) fn dropped(&self) {
        self.dropped.set(true);
    }

    /// Something was sent or answered.
    pub(crate) fn tell(&self) {
        for waiting in self.waiting.take() {
            waiting.wake();
        }
    }
}

/// Once the host of `host`'s editor answered every change it made, or that it refused one.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn settled(host: &crate::host::Host) -> Result<(), String> {
    host.waker.wake();
    std::future::poll_fn(|context| {
        if host.holds_changes() || host.sending.unanswered.get() > 0 {
            let waiting = context.waker().clone();
            host.sending.waiting.borrow_mut().push(waiting);
            return std::task::Poll::Pending;
        }
        std::task::Poll::Ready(match host.sending.refused.get() {
            Some(error) => Err(format!("a change was not made: {error}")),
            None if host.sending.dropped.get() => Err(
                "a change was not made: this account may only view the block, or it is not open"
                    .to_owned(),
            ),
            None => Ok(()),
        })
    })
    .await
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static RUNS: Cell<bool> = const { Cell::new(false) };
}

/// Runs `run` on the block `opening` opens, with what the program was started with, and ends the
/// program once every change it made was taken: with 0, or with 1 once it said on standard error
/// what failed.
#[cfg(target_arch = "wasm32")]
pub(crate) fn open<F>(
    opening: crate::Opening,
    run: fn(crate::Editor, Vec<String>) -> F,
) -> Box<dyn std::any::Any>
where
    F: std::future::Future<Output = Result<(), String>> + 'static,
{
    if RUNS.replace(true) {
        // What serves it was made anew. Part of it may be done, so it does not run again.
        end(Err(
            "the block was let go of as the command ran; read it before you try again".to_owned(),
        ));
    }
    let editor = opening.editor();
    let host = editor.host();
    crate::asked::spawn(async move {
        let ran = run(editor, std::env::args().skip(1).collect()).await;
        let settled = settled(&host).await;
        end(ran.and(settled));
    });
    Box::new(())
}

#[cfg(target_arch = "wasm32")]
fn end(ran: Result<(), String>) -> ! {
    std::process::exit(match ran {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("be: {error}");
            1
        }
    })
}

#[cfg(test)]
mod tests;
