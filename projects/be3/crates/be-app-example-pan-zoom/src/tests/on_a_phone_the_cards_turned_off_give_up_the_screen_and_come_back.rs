use super::*;

#[test]
fn on_a_phone_the_cards_turned_off_give_up_the_screen_and_come_back() {
    let mut test = editor().with_size(Vec2::new(390.0, 844.0)).on_phone();
    test.settle();
    let stage = test.rect_of("pan_zoom.stage");
    assert!(test.shown("dock.compact"));

    test.run_action("dock.show.cards");
    test.settle();
    assert!(
        !test.shown("dock.compact"),
        "with no pane left none are gathered"
    );
    assert!(test.rect_of("pan_zoom.stage").height() > stage.height() + 100.0);

    test.run_action("dock.show.cards");
    test.settle();
    assert!(test.shown("pan_zoom.title"), "its pane is unfolded");
    assert_eq!(test.rect_of("pan_zoom.stage"), stage);
}
