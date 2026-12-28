use super::*;

/// An app in the middle of a scroll that has yet to take in its input can't be asked for the picture
/// it owes. A frame that waited for that in vain went without it like any other.
#[test]
fn a_picture_that_waits_for_the_input_to_be_taken_in_is_due() {
    let ask = |pacing: &mut Pacing, number, holds_input| {
        pacing.ask(Asking {
            drawing: true,
            now: frame(number),
            pass: number,
            held: false,
            holds_input,
        })
    };
    let mut pacing = Pacing::default();
    for number in 1..=u64::from(MISSES) {
        assert!(!pacing.behind());
        assert!(!pacing.shows_earlier(frame(number), false));
        pacing.need();
        assert_eq!(ask(&mut pacing, number, true), Ask::AfterInput);
        pacing.went_without(frame(number));
        assert!(pacing.frame_ended(frame(number)));
    }
    assert!(pacing.behind());

    // It did not rest, but nothing is under way to show.
    assert!(!pacing.shows_earlier(frame(4), false));
    assert!(pacing.behind());
    assert_eq!(ask(&mut pacing, 4, true), Ask::AfterInput);
    // It took its input in within the frame, and drew.
    assert_eq!(ask(&mut pacing, 4, false), Ask::Draw);
    presents(&mut pacing, 4);
    assert!(!pacing.frame_ended(frame(4)));
}
