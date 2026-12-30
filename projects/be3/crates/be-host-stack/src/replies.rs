//! Replies to the page's commands: a command carries a `Reply`, which holds what the answer calls
//! back, and the worker sends the answer with it. The page runs it as it takes the update that
//! carries it (`take_updates`), so what it reads then has what the worker did before answering.

/// What a sent or dropped reply left for the page to do.
pub(crate) type Answer = Box<dyn FnOnce() + Send>;

/// Where the answer to a command goes: none once it was answered. Dropped unanswered, it calls
/// nothing back; what it holds is dropped by the page too, or on the worker's thread once the
/// stack stopped.
pub(crate) struct Reply<T: 'static>(Option<Box<dyn FnOnce(T) + Send>>);

/// Why a command carrying a reply is refused at once: no stack runs to answer it.
pub(crate) const NO_STACK: &str = "Open an organization first.";

/// What a caller that waits hears of a command dropped unanswered (`pair`).
const STOPPED: &str = "The organization was closed before this was answered.";

/// What a command's reply is answered with when no stack runs to answer it.
pub(crate) trait Refusal {
    fn refused() -> Self;
}

impl<T> Refusal for Result<T, String> {
    fn refused() -> Self {
        Err(NO_STACK.to_owned())
    }
}

/// A child's change with no stack: nothing says what became of it.
impl Refusal for crate::ChildAnswer {
    fn refused() -> Self {
        Self::Lost
    }
}

/// An undo or a redo with no stack: it came to no move.
impl Refusal for Option<be_block_content::BlockMove> {
    fn refused() -> Self {
        None
    }
}

/// The device keeps all of nothing.
impl Refusal for () {
    fn refused() -> Self {}
}

/// A flush with no stack: nothing is unsaved.
impl Refusal for u64 {
    fn refused() -> Self {
        0
    }
}

/// A reply whose answer runs `reply` on the page. With no stack running, `reply` is answered at
/// once with its refusal, and the command it goes with is dropped.
pub(crate) fn expect<T: Refusal>(reply: impl FnOnce(T) + Send + 'static) -> Reply<T> {
    expect_or(reply, T::refused)
}

/// A reply whose answer runs `reply` on the page, which `refused` answers at once with no stack
/// running: for a reply whose refusal depends on what was asked.
pub(crate) fn expect_or<T>(
    reply: impl FnOnce(T) + Send + 'static,
    refused: impl FnOnce() -> T,
) -> Reply<T> {
    if crate::with_stack(|_| ()).is_none() {
        reply(refused());
        return Reply(None);
    }
    Reply::new(reply)
}

/// A reply and what it is answered with, for a caller that waits: an error too once it is dropped
/// unanswered.
pub(crate) fn pair<T: Send + 'static>() -> (
    Reply<Result<T, String>>,
    impl crate::Request<Result<T, String>>,
) {
    let (sender, answer) = tokio::sync::oneshot::channel();
    let reply = expect(move |answer| {
        let _ = sender.send(answer);
    });
    let answered = async move { answer.await.unwrap_or_else(|_| Err(STOPPED.to_owned())) };
    (reply, answered)
}

impl<T: Send> Reply<T> {
    pub(crate) fn send(mut self, answer: T) {
        if let Some(reply) = self.0.take() {
            crate::seen::hold_answer(Box::new(move || reply(answer)));
        }
    }
}

impl<T> Reply<T> {
    /// One the worker asks itself, or whose stack is known to run (`expect`).
    pub(crate) fn new(reply: impl FnOnce(T) + Send + 'static) -> Self {
        Self(Some(Box::new(reply)))
    }
}

impl<T> Drop for Reply<T> {
    fn drop(&mut self) {
        if let Some(reply) = self.0.take() {
            crate::seen::hold_answer(Box::new(move || drop(reply)));
        }
    }
}
