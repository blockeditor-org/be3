//! What a request to close be-host's window comes to.

/// What a request to close the window comes to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CloseAnswer {
    /// The login session's power closes its programs first (or logs out), and closes the
    /// window once they did.
    Wait,
    /// The window closes now.
    Close,
    /// Something is unsaved: the person is asked whether to discard it.
    Ask,
}

/// The person is asked first about what is unsaved (`unsaved`, which flushes what is owed),
/// unless they answered already (`discard_answered`); then the login session's power, on every
/// close: in a login session a close logs out, closing the session's programs before the window,
/// which closes once they did with nothing more to ask. Asked after the power, the question
/// would come once the log out closed the window by itself, which skips it.
pub(crate) fn close_answer(
    power_allows: impl FnOnce() -> bool,
    discard_answered: bool,
    unsaved: impl FnOnce() -> bool,
) -> CloseAnswer {
    if !discard_answered && unsaved() {
        CloseAnswer::Ask
    } else if power_allows() {
        CloseAnswer::Close
    } else {
        CloseAnswer::Wait
    }
}
