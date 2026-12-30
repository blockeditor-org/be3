use std::time::Duration;

use super::*;

#[test]
fn what_is_sent_asks_for_a_frame_and_waits_for_the_session() {
    let mut run = Run::<()>::new(Session::new("Test", None), Surroundings::default());
    run.session.start(0);
    let due = |run: &Run<()>| run.pacing.will_draw(Duration::ZERO, 1);
    assert!(run.send_for_frame(Vec::new()).is_empty());
    assert!(!due(&run), "nothing sent asks for no frame");

    let sent = run.send_for_frame(vec![AppCall::Paintings]);
    assert!(
        sent.is_empty(),
        "a session that has not connected is sent nothing yet"
    );
    assert!(due(&run), "what is sent asks for a frame");

    connect(&mut run);
    assert!(
        matches!(run.deliverable().as_slice(), [AppCall::Paintings]),
        "once it runs, what was queued goes"
    );
    assert!(
        matches!(
            run.queue([AppCall::Surroundings(Surroundings::default())])
                .as_slice(),
            [AppCall::Surroundings(_)]
        ),
        "and what is queued after goes at once"
    );
}
