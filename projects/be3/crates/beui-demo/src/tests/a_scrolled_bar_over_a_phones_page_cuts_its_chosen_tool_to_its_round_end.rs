use super::*;

/// The bar holds more tools than its page is wide: whichever of them shows at its end ends as it
/// does, though it isn't the last.
#[test]
fn a_scrolled_bar_over_a_phones_page_cuts_its_chosen_tool_to_its_round_end() {
    let mut test = a_bar_of_many_tools(true);
    let bar = test.rect_of("bar");
    test.scroll(bar.center(), Vec2::new(100.0, 0.0));
    test.settle();
    assert_eq!(test.rect_of("bar"), bar);
    let first = test.rect_of("tool.0");
    assert!(first.min.x < bar.min.x, "it scrolled: {first:?} in {bar:?}");
    test.snapshot("a_scrolled_bar_over_a_phones_page_cuts_its_chosen_tool_to_its_round_end");
}
