use super::*;

#[test]
fn a_tab_of_pages_over_one_another_is_named_after_the_one_shown() {
    let mut stack = pages(Vec2::new(1000.0, 700.0));
    stack.open(10, true);
    stack.opens_in.set(Some(dock::DockOpensIn::Over(10)));
    stack.open(11, true);
    stack.harness.settle();
    stack.harness.find("dock.tab.11.close");
    stack.presses("dock.tabs.back");
    stack.harness.find("dock.tab.10.close");
}
