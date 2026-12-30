use super::*;
use crate::host::LONGEST;

/// Each edit of a view block is written to the device and sent to the server, so a scroll that
/// says where it is on every frame would cost far more than drawing it.
#[test]
fn view_state_is_sent_once_it_is_still_and_every_few_seconds_at_least() {
    let mut fixture = Fixture::new();
    const FRAME: Duration = Duration::from_millis(10);

    // Twelve seconds of scrolling.
    let sent: usize = (0..1_200)
        .map(|line| {
            let next = fixture.frame(FRAME, Some(line));
            assert!(next.is_none_or(|next| next <= LONGEST));
            assert_eq!(fixture.kept(), Some(line), "the editor reads it at once");
            fixture.sent()
        })
        .sum();
    assert_eq!(sent, 2, "every five seconds");

    // One wake-up sends where it ended, and none follows.
    let next = fixture.frame(FRAME, None).expect("what is held is due");
    assert_eq!(fixture.sent(), 0);
    assert_eq!(fixture.frame(next, None), None);
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(1_199)));
    assert_eq!(fixture.frame(LONGEST, None), None);
    assert_eq!(fixture.sent(), 0);

    // What an editor changes over several frames goes whole, in one edit.
    fixture.frame(FRAME, Some(7));
    fixture.frame(FRAME, Some(8));
    fixture.editor.set_view_state(None, Some(&Caret(9)));
    assert_eq!((fixture.sent(), fixture.heard()), (0, Some(1_199)));
    fixture.frame(LONGEST, None);
    assert_eq!(
        (fixture.sent(), fixture.heard(), fixture.heard_caret()),
        (1, Some(8), Some(9))
    );
}
