use super::*;

#[test]
fn a_closed_anchored_view_and_a_hidden_view_stay_until_their_frame_is_taken_in() {
    let mut shown = Shown::default();
    let old = layout(&[1, 2]);
    let now = shown.place(&old, layout(&[1]), |screen| screen == ScreenId(2));
    assert_eq!(now, old, "the closed anchored view is still laid out");
    assert_eq!(shown.presented().closed, Some(layout(&[1])));
    assert_eq!(shown.presented().closed, None, "it closes once");

    let mut shown = Shown::default();
    let holds = |placement: &ScreenPlacement| Some(*placement);
    shown.keep_left_out(&layout(&[1, 2]), &layout(&[1]), holds);
    assert_eq!(shown.kept_placements(), vec![placement(2, 2)]);
    assert_eq!(shown.retained_surfaces(&layout(&[1])), vec![1, 2]);
    shown.keep_left_out(&layout(&[1]), &layout(&[1, 2]), holds);
    shown.release_kept(|_| true);
    assert!(
        shown.keeps(ScreenId(2)),
        "shown again, it waits for its new frame"
    );
    assert!(shown.presented().kept);
    shown.release_kept(|_| true);
    assert!(!shown.keeps(ScreenId(2)), "its new frame was taken in");
}
