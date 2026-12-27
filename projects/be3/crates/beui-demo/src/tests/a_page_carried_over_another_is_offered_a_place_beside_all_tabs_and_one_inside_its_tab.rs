use super::*;
use beui_host::native::testing::Target;

#[test]
fn a_page_carried_over_another_is_offered_a_place_beside_all_tabs_and_one_inside_its_tab() {
    let mut test = demo(WIDE);
    open_beside(&mut test, Page::Buttons);
    open_beside(&mut test, Page::Text);
    let close = format!("dock.tab.{}.close", tab(Page::Docking));
    let from = test.rect_of(&close).center() - Vec2::new(50.0, 0.0);
    let onto = format!("dock.tab.{}.close", tab(Page::Buttons));
    let onto = test.rect_of(&onto).center() - Vec2::new(40.0, 0.0);
    let over = |test: &mut DocumentTest, to: Pos2, says: &str, name: &str| {
        test.hover(Target::point(to));
        test.settle();
        let root = test.document().root().expect("the demo built a root");
        assert_eq!(showing(test.document(), root, says), 1, "it says {says}");
        test.snapshot(name);
    };
    test.down(Target::point(from), beui::PointerButton::Primary);
    let middle = WIDE.y * 0.6;
    over(
        &mut test,
        pos2(WIDE.x - 100.0, middle),
        "In this tab, beside Text",
        "docking_inside_the_tab_shown",
    );
    over(
        &mut test,
        pos2(WIDE.x - 10.0, middle),
        "Beside all tabs",
        "docking_beside_all_tabs",
    );
    over(
        &mut test,
        onto,
        "Group with Buttons",
        "docking_into_another_tab",
    );
}
