//! What a request to close be-host's window comes to, under its own UI and under a root.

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

/// The login session's power is asked first, on every close, even once the person answered
/// (`discard_answered`): in a login session a close logs out, closing the session's programs
/// before the window. Then a close the person answered goes through, and else one with nothing
/// unsaved, which `unsaved` answers last, as it flushes what is owed.
pub(crate) fn close_answer(
    power_allows: impl FnOnce() -> bool,
    discard_answered: bool,
    unsaved: impl FnOnce() -> bool,
) -> CloseAnswer {
    if !power_allows() {
        CloseAnswer::Wait
    } else if discard_answered || !unsaved() {
        CloseAnswer::Close
    } else {
        CloseAnswer::Ask
    }
}
