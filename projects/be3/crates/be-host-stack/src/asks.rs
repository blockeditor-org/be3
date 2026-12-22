//! The calls of the stack's instance that wait for the stack to know enough to answer them, such as
//! one for the editor of a block it has yet to list.

use std::cell::RefCell;

use tokio::sync::oneshot;

#[cfg(test)]
mod tests;

/// One call that waits: whether it was answered, none while it still waits.
type Waiting = Box<dyn FnMut() -> Option<bool>>;

#[derive(Default)]
pub(crate) struct Asks(RefCell<Vec<Waiting>>);

impl Asks {
    /// What `answer` says: now, or at the first step it says something. None if the stack stopped
    /// first. It is asked no more once what this answers is dropped, as a call given up on is.
    pub(crate) fn ask<T: 'static>(
        &self,
        mut answer: impl FnMut() -> Option<T> + 'static,
    ) -> impl Future<Output = Option<T>> + 'static {
        let (sender, answered) = oneshot::channel();
        match answer() {
            Some(said) => drop(sender.send(said)),
            None => {
                let mut sender = Some(sender);
                self.0.borrow_mut().push(Box::new(move || {
                    if sender.as_ref().is_none_or(oneshot::Sender::is_closed) {
                        return Some(false);
                    }
                    let said = answer()?;
                    Some(sender.take()?.send(said).is_ok())
                }));
            }
        }
        async move { answered.await.ok() }
    }

    /// Asks what waits again. Whether any was answered.
    pub(crate) fn step(&self) -> bool {
        let mut answered = false;
        for mut waiting in self.0.take() {
            match waiting() {
                Some(told) => answered |= told,
                None => self.0.borrow_mut().push(waiting),
            }
        }
        answered
    }
}
