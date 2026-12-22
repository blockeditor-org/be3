use super::*;

const SECOND_ITEM: &str = "text.checkbox.10";

fn checked(test: &DocumentTest) -> bool {
    let checkbox = test.document().find_test_id(SECOND_ITEM).unwrap();
    test.document().api::<ToggleApi>(checkbox).checked().get()
}

#[test]
fn the_rich_text_page_renders_its_blocks_and_edits_them_through_them() {
    let mut test = alone(WIDE, Page::RichText);
    let root = test.document().root().expect("the demo built a root");
    assert_eq!(
        showing(test.document(), root, "2."),
        1,
        "numbered items count up"
    );

    assert!(!checked(&test));
    test.click(SECOND_ITEM);
    test.frame(Vec::new());
    assert!(
        checked(&test),
        "a checkbox the page renders checks its item"
    );
    test.snapshot("rich_text_blocks");
}
