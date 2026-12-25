use super::*;

/// Each edit of a view block is written to the device and sent to the server, so a scroll that
/// says where it is on every frame would cost far more than drawing it.
#[test]
fn view_state_is_sent_at_once_and_then_every_few_seconds_at_most() {
    let mut fixture = Fixture::new();
    const FRAME: Duration = Duration::from_millis(10);

    // Twelve seconds of scrolling.
    let sent: usize = (0..1_200)
        .map(|line| {
            let next = fixture.frame(FRAME, Some(line));
            assert!(next.is_none_or(|next| next <= EACH));
            assert_eq!(fixture.kept(), Some(line), "the editor reads it at once");
            fixture.sent()
        })
        .sum();
    assert_eq!(sent, 3, "as it starts, and every five seconds");

    // One wake-up sends where it ended, and none follows.
    let next = fixture.frame(FRAME, None).expect("what is held is due");
    assert_eq!(fixture.sent(), 0);
    assert_eq!(fixture.frame(next, None), None);
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(1_199)));
    assert_eq!(fixture.frame(EACH, None), None);
    assert_eq!(fixture.sent(), 0);

    // What a person does once goes at once, and what they do with it in one edit after.
    assert_eq!(fixture.frame(FRAME, Some(7)), None);
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(7)));
    fixture.frame(FRAME, Some(8));
    fixture.editor.set_view_state(Some(&Caret(9)));
    assert_eq!(fixture.sent(), 0);
    fixture.frame(EACH, None);
    assert_eq!(
        (fixture.sent(), fixture.heard(), fixture.heard_caret()),
        (1, Some(8), Some(9))
    );
}
