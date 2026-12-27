use super::*;

#[test]
fn the_tree_sample_opens_on_the_left_of_a_row_and_its_menu_from_its_button() {
    let mut test = alone(WIDE, Page::Tree);
    test.context().preferences().set_layer(
        beui::PreferenceSource::System,
        beui::PreferenceLayer {
            pointer: Some(beui::MainPointer::Coarse),
            ..beui::PreferenceLayer::EMPTY
        },
    );
    test.frame(Vec::new());
    let tall = test.rect_of("demo.tree.1.row").height();
    assert!(tall >= 48.0, "rows are tall enough to tap, not {tall}");

    let row = test.rect_of("demo.tree.1.row");
    let toggle = test.rect_of("demo.tree.1.chevron");
    assert!(
        toggle.left() < row.left() - 40.0,
        "the whole indent beside a row opens and closes it"
    );
    test.click(pos2(toggle.left() + 2.0, row.center().y));
    test.frame(Vec::new());
    assert!(
        !test.shown("demo.tree.2.row"),
        "tapping the left of a folder closes it"
    );

    test.click("demo.tree.5.more");
    test.frame(Vec::new());
    let root = test.document().root().expect("the demo has a root");
    assert!(
        showing(test.document(), root, "Rename") > 0,
        "the row's button opens its menu"
    );
    test.snapshot("tree_for_a_finger_with_a_row_menu");
}
