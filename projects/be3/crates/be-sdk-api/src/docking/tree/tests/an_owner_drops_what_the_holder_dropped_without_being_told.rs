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
    let mut put = floating(&made, 10.0).to_vec();
    put.push(moved);
    ends.drag(put, vec![]);

    assert_eq!(ends.hear_up(), Some(Err(DockRefusal::Overtaken)));
    assert_eq!(ends.tabs(), ["log"], "no part of it is carried out");
    assert!(ends.hear_down());
    assert_eq!(ends.hear_up(), Some(Ok(())), "the guest made it again");
    assert_eq!(ends.tabs(), ["find"]);
    ends.settle();

    // One made with more of the owner's edits than it sent changes nothing there.
    ends.guest.open.push("log".to_owned());
    ends.declare();
    let mut owner = ends.guest.tree.clone();
    let ahead = DockEdit {
        against: owner.now.owned + 1,
        ..DockEdit::default()
    };
    assert_eq!(owner.hear(&ahead), Err(DockRefusal::Ahead));
    assert_eq!(owner, ends.guest.tree);
}
