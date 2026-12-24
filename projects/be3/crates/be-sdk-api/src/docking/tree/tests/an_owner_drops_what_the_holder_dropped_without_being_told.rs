use super::*;

#[test]
fn an_owner_drops_what_the_holder_dropped_without_being_told() {
    let mut ends = Ends::new();
    ends.guest.open = vec!["log".to_owned()];
    ends.declare();
    ends.settle();

    // The guest closes the panel and opens another as the user carries the first to a window.
    ends.guest.open = vec!["find".to_owned()];
    ends.declare();
    let made = DockNodeId::Made(1);
    let log = ends.holder.node(&own("log")).cloned().expect("it is open");
    let moved = DockTreeNode {
        parent: Some(DockParent {
            up: 0,
            id: made.clone(),
        }),
        place: DockNodePlace::At(0),
        ..log
    };
    ends.drag(vec![node(made, None, window(10.0), stack()), moved], vec![]);

    assert_eq!(ends.hear_up(), Some(Err(DockRefusal::Overtaken)));
    assert_eq!(ends.tabs(), ["log"], "no part of it is carried out");
    assert!(ends.hear_down());
    assert_eq!(ends.hear_up(), Some(Ok(())), "the guest made it again");
    assert_eq!(ends.tabs(), ["find"]);
    ends.settle();
}
