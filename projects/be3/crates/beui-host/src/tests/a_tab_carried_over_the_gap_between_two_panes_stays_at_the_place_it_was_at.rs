use super::*;

/// Tab 2, never opened, is shown by its name in the opening. On the splitter between the two panes it
/// stays in the opening it was in last, from either side, and goes on from there.
#[test]
fn a_tab_carried_over_the_gap_between_two_panes_stays_at_the_place_it_was_at() {
    let _root = crate::reactive::RootScope::new();
    let mut docks = docks(false);
    let (left, right) = (docks.content(1), docks.content(3));
    let gap = pos2((left.right() + right.left()) / 2.0, right.center().y);

    docks.carry();
    docks.over(right.center());
    let name = docks.harness.find("dock.unopened");
    assert!(docks.opening().contains_rect(docks.harness.rect(name)));
    let middle = docks.opening();
    docks.over(gap);
    assert_eq!(docks.opening(), middle, "from the middle of the pane");

    docks.over(in_from(right, Side::Left, DEEP));
    let beside = docks.opening();
    assert_ne!(beside, middle);
    docks.over(gap);
    assert_eq!(docks.opening(), beside, "from its side");
    docks.over(in_from(left, Side::Below, DEEP));
    assert_ne!(docks.opening(), beside, "on to the other pane");
}
