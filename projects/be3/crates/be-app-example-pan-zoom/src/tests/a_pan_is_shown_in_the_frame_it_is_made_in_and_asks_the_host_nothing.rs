use super::*;

#[test]
fn a_pan_is_shown_in_the_frame_it_is_made_in_and_asks_the_host_nothing() {
    let mut test = editor();
    test.settle();
    test.take_requests();
    test.take_view_changes();
    let before = test.rect_of("pan_zoom.card.4");

    let by = Vec2::new(12.0, -30.0);
    test.scroll("pan_zoom.stage", by);

    assert!(test.take_view_changes().is_empty());
    assert_eq!(test.take_requests().len(), 0);
    assert_eq!(test.rect_of("pan_zoom.card.4"), before.translate(-by));
}
