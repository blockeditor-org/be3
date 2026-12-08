use super::*;

#[test]
fn a_placer_is_hit_everywhere_but_where_its_children_that_take_input_are() {
    // With no child that takes input, the placer takes every press.
    assert_eq!(placer_hit(Area::Whole, (100, 80), Vec::new()), Area::Whole);
    assert!(takes_input(ChildMode::Live));
    assert!(takes_input(ChildMode::Active));
    assert!(takes_input(ChildMode::InPlace));
    assert!(!takes_input(ChildMode::Passive));
    assert!(!takes_input(ChildMode::Preview));
    assert!(runs_editor(ChildMode::Preview));
    assert!(!runs_editor(ChildMode::Hidden));

    // A live child at its left leaves the placer the rest.
    let Area::Region(rects) = placer_hit(
        Area::Whole,
        (100, 80),
        vec![(rect((0.0, 0.0), (40.0, 80.0)), Vec::new())],
    ) else {
        panic!("the placer is hit only around its child");
    };
    assert_eq!(rects, vec![rect((40.0, 0.0), (100.0, 80.0))]);

    // A placer hit only in part as its own placer shows it (a child taking the frame, hit only
    // where it is placed) keeps to that part around its children, and one hit nowhere stays so.
    let placed = rect((20.0, 0.0), (100.0, 80.0));
    let child = (rect((0.0, 0.0), (40.0, 80.0)), Vec::new());
    assert_eq!(
        placer_hit(Area::Region(vec![placed]), (100, 80), vec![child.clone()]),
        Area::Region(vec![rect((40.0, 0.0), (100.0, 80.0))])
    );
    assert_eq!(
        placer_hit(Area::Region(vec![placed]), (100, 80), Vec::new()),
        Area::Region(vec![placed])
    );
    assert_eq!(
        placer_hit(Area::Nowhere, (100, 80), vec![child]),
        Area::Nowhere
    );
}
