use be_sdk_beui::beui::Rect;

use super::*;

#[test]
fn the_add_card_points_at_the_pages_tab_and_a_press_beside_it_cancels() {
    let tab = Rect::from_min_size(Pos2::new(8.0, -36.0), Vec2::new(180.0, 32.0));
    let test = BeuiTest::editing(Uuid::new_v4()).with_top_bar(false);
    let test = test.in_tab(Some(tab));
    let host = test.host().clone();
    let mut fixture = Fixture { test, host };
    containers_hold_blocks(&mut fixture);
    my_files(&mut fixture, Vec::new());
    fixture.settle();

    fixture.new();
    fixture.test.show_picker(Vec2::new(240.0, 160.0), true);
    fixture.settle();
    fixture
        .test
        .snapshot("the_add_card_points_at_the_pages_tab");

    let beside = Pos2::new(tab.left() + 400.0, tab.bottom() + 300.0);
    fixture.test.click(beside);
    fixture.settle();
    assert!(
        fixture.test.placed_picker().is_none(),
        "a press beside the card cancels the pick"
    );
}
