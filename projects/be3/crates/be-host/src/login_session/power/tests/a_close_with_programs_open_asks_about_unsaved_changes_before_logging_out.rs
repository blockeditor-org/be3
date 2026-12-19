use crate::closing::{CloseAnswer, close_answer};

use super::*;

/// A close in a login session with programs open asks about what is unsaved before it begins
/// to log out, as one with none does: once the log out closed the programs, the window closes
/// by itself, which would skip the question.
#[test]
fn a_close_with_programs_open_asks_about_unsaved_changes_before_logging_out() {
    let mut control = Recorder::default();
    control.windows = 1;
    let mut power = Power::default();
    power.log_in();
    assert_eq!(
        close_answer(|| power.close(&mut control), false, || true),
        CloseAnswer::Ask
    );
    assert_eq!(
        power.availability().ending,
        None,
        "nothing logs out until the person answers"
    );
    assert_eq!(
        close_answer(|| power.close(&mut control), true, || unreachable!()),
        CloseAnswer::Wait,
        "answered, it logs out"
    );

    control.windows = 0;
    let mut alone = Power::default();
    alone.log_in();
    assert_eq!(
        close_answer(|| alone.close(&mut control), false, || true),
        CloseAnswer::Ask,
        "with no programs it asks alike"
    );
}
