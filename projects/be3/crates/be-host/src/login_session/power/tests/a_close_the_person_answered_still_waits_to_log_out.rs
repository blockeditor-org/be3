use crate::closing::{CloseAnswer, close_answer};

use super::*;

/// The root's Close (the person answered) or the shell closing itself in a login session still
/// logs out first, and closes once the session's programs did.
#[test]
fn a_close_the_person_answered_still_waits_to_log_out() {
    let mut control = Recorder::default();
    control.windows = 1;
    let mut power = Power::default();
    power.log_in();
    let answer = close_answer(|| power.close(&mut control), true, || unreachable!());
    assert_eq!(answer, CloseAnswer::Wait);
    assert_eq!(
        power.availability().ending,
        Some(SessionEnd::LogOut),
        "closing logs out"
    );

    power.frame(&mut control);
    control.windows = 0;
    power.frame(&mut control);
    assert_eq!(
        close_answer(|| power.close(&mut control), true, || unreachable!()),
        CloseAnswer::Close,
        "once the programs closed, the answered close goes through"
    );

    assert_eq!(close_answer(|| true, false, || true), CloseAnswer::Ask);
    assert_eq!(close_answer(|| true, false, || false), CloseAnswer::Close);
}
