//! The calls of the stack's instance that wait for the stack to know enough to answer them, such as
//! one for the editor of a block it has yet to list.

use std::cell::RefCell;

use tokio::sync::oneshot;

#[cfg(test)]
mod tests;

/// One call that waits: done once it was answered or given up on, none while it still waits.
type Waiting = Box<dyn FnMut() -> Option<()>>;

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
                        return Some(());
                    }
                    let said = answer()?;
                    drop(sender.take()?.send(said));
                    Some(())
                }));
            }
        }
        async move { answered.await.ok() }
    }

    /// Asks what waits again.
    pub(crate) fn step(&self) {
        let mut waiting = self.0.take();
        waiting.retain_mut(|waiting| waiting().is_none());
        self.0.borrow_mut().extend(waiting);
    }
}
