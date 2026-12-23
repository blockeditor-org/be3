use std::time::Duration;

use crate::pacing::Asking;

use super::*;

/// A key sent while a frame is in flight may have missed it, and a frame whose app still holds
/// input took it in only once the next one is drawn.
#[test]
fn what_is_sent_is_taken_in_once_a_frame_asked_for_after_it_is_drawn() {
    let mut run = running();
    assert!(run.took_in(run.last_sent()), "nothing was sent");
    let asks = |run: &mut Run<()>, pass| {
        let asked = run.pacing.ask(Asking {
            drawing: true,
            now: Duration::ZERO,
            pass,
            held: false,
            holds_input: false,
        });
        assert_eq!(asked, crate::pacing::Ask::Draw);
    };
    let presents = |run: &mut Run<()>, waiting| {
        let again = Some(Duration::ZERO);
        run.pacing.presented(Duration::ZERO, false, again, waiting);
    };
    run.pacing.need();
    asks(&mut run, 1);
    run.send_for_frame(vec![AppCall::Paintings]);
    let sent = run.last_sent();
    assert!(!run.took_in(sent));
    presents(&mut run, false);
    assert!(
        !run.took_in(sent),
        "the frame in flight was asked for before"
    );
    asks(&mut run, 2);
    presents(&mut run, true);
    assert!(!run.took_in(sent), "the app still holds some of it");
    asks(&mut run, 3);
    // More sent since, as by a pointer that keeps moving, does not put it off.
    run.send_for_frame(vec![AppCall::Paintings]);
    presents(&mut run, false);
    assert!(run.took_in(sent));
    assert!(!run.took_in(run.last_sent()));
}
