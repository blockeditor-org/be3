use std::pin::pin;
use std::task::Context;

use super::*;

/// A stack that is slow to save, or never answers, keeps no app from sending what it holds back.
#[test]
fn the_apps_are_asked_for_their_last_edits_while_the_stack_has_yet_to_answer() {
    let away = Away::default();
    let asked = Cell::new(false);
    let more = async || {
        asked.set(true);
        true
    };
    let silent = || -> Answer<()> { Box::pin(std::future::pending()) };
    let mut went = pin!(away.went(silent(), more, silent));

    let context = &mut Context::from_waker(Waker::noop());
    assert!(went.as_mut().poll(context).is_pending());
    assert!(asked.get());
}
