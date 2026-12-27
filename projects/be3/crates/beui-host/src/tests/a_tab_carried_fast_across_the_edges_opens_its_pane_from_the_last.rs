use super::*;

#[test]
fn a_tab_carried_fast_across_the_edges_opens_its_pane_from_the_last() {
    let _root = crate::reactive::RootScope::new();
    let mut docks = docks(false);
    let page = docks.content(3);
    docks.carry();
    for side in [Side::Above, Side::Below] {
        let at = in_from(page, side, DEEP);
        docks.harness.frame(vec![Input::PointerMoved(at)]);
    }
    let opening = docks.opening();
    assert!(
        opening.top() > page.center().y && opening.top() < page.bottom(),
        "out of the bottom edge: {opening:?}"
    );
    docks.harness.frames_to_settle();
    assert_eq!(docks.opening().bottom(), page.bottom());
}
