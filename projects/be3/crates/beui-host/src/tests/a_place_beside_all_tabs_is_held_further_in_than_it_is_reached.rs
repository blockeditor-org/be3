use super::*;

#[test]
fn a_place_beside_all_tabs_is_held_further_in_than_it_is_reached() {
    let _root = crate::reactive::RootScope::new();
    let mut docks = docks(false);
    let page = docks.content(3);
    let row = docks
        .harness
        .center(dock_tab(docks.harness.document(), docks.root, "Tab 3"));
    docks.carry();
    // Beside all tabs, it opens beside their row too.
    let mut beside_all = |deep: f32| {
        docks.over(in_from(page, Side::Right, deep));
        docks.opening().top() < row.y
    };
    assert!(!beside_all(30.0));
    assert!(beside_all(20.0));
    assert!(beside_all(46.0), "held to 48 points");
    assert!(!beside_all(50.0));
    assert!(!beside_all(30.0), "let go, it is reached at the edge again");
}
