use super::*;

#[test]
fn a_place_beside_all_tabs_is_held_further_in_than_it_is_reached() {
    let _root = crate::reactive::RootScope::new();
    let mut docks = docks(false);
    let page = docks.content(3);
    docks.carry();
    let mut says = |deep: f32| {
        docks.over(in_from(page, Side::Right, deep));
        docks.says().expect("it is over a place")
    };
    let (outer, inner) = ("Beside all tabs", "In this tab, beside Tab 3");
    assert_eq!(says(30.0), inner);
    assert_eq!(says(20.0), outer);
    assert_eq!(says(46.0), outer, "held to 48 points");
    assert_eq!(says(50.0), inner);
    assert_eq!(says(30.0), inner, "let go, it is reached at the edge again");
}
