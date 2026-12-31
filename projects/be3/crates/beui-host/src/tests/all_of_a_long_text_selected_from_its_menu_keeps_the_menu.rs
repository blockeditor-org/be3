use super::*;

#[test]
fn all_of_a_long_text_selected_from_its_menu_keeps_the_menu() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new(&"Hello there\n".repeat(60));
    let caret = text.at(5, 0.0);
    text.tap(caret);
    text.tap(caret);
    let all = find_text(
        text.harness.document(),
        text.root,
        "Select All",
        Match::Exact,
    );
    let all = text.harness.center(all.expect("the menu is open"));
    text.tap(all);
    assert_eq!(text.state.selection_ranges(), [0..60 * 12]);
    assert_eq!(text.offers(), ["Copy", "Cut", "Paste"], "over what shows");
}
