use super::*;

/// The tab holds documents 3, 4 and, after them, 2, each in a pane.
#[test]
fn a_document_carried_over_its_own_tab_of_three_panes_is_shown_only_where_it_would_go() {
    let _root = crate::reactive::RootScope::new();
    let mut docks = docks(true);
    let beside = in_from(docks.content(4), Side::Right, DEEP);
    docks.land(beside);
    let (second, third, fourth) = (docks.content(2), docks.content(3), docks.content(4));

    docks.carry();
    let shown = |docks: &Docks| docks.harness.document().find_test_id("dock.drop").is_some();
    docks.over(second.center());
    assert!(!shown(&docks), "on its own page it would stay as it is");
    assert_eq!(docks.content(3), third);
    let between = pos2((third.right() + fourth.left()) / 2.0, third.center().y);
    docks.over(between);
    assert!(!shown(&docks), "nor is there a place between two panes");
    docks.over(third.center());
    assert_eq!(docks.opening().left_bottom(), third.left_bottom());
    assert!(
        docks.opening().width() < third.width() * 2.0,
        "in that pane"
    );
    docks.harness.up(third.center(), PointerButton::Primary);
    docks.harness.frames_to_settle();
    assert_eq!(docks.content(2).left_bottom(), third.left_bottom());
}
