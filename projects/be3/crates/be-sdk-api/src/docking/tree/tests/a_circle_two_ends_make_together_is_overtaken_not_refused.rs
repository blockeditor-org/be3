use super::*;

#[test]
fn a_circle_two_ends_make_together_is_overtaken_not_refused() {
    let mut ends = Ends::new();
    let group = |id: &DockNodeId, parent: &DockNodeId| {
        node(
            id.clone(),
            Some(parent),
            DockNodePlace::At(0),
            DockNodeKind::Tab(DockTabHold::Locked),
        )
    };
    let inside = |id: &DockNodeId, parent: &DockNodeId| {
        node(id.clone(), Some(parent), DockNodePlace::Body, stack())
    };
    let (a, b) = (own("a"), own("b"));
    let (in_a, in_b) = (own("in a"), own("in b"));
    let main = own("main");
    let two = vec![
        group(&a, &main),
        group(&b, &main),
        inside(&in_a, &a),
        inside(&in_b, &b),
    ];
    ends.drag(two, Vec::new());
    let heard = ends.down.pop_front().expect("the holder said so");
    ends.guest.tree.hear(&heard).expect("it stands");

    let edit = ends.guest.tree.change(vec![group(&a, &in_b)], Vec::new());
    let edit = edit.expect("alone it is a tree").expect("it moves a group");
    ends.drag(vec![group(&b, &in_a)], Vec::new());

    assert_eq!(ends.holder.take(&edit), Err(DockRefusal::Overtaken));
    let heard = ends.down.pop_front().expect("the holder said so");
    ends.guest.tree.hear(&heard).expect("it stands");
    let held: Vec<_> = ends.holder.nodes().collect();
    let owned: Vec<_> = ends.guest.tree.nodes().collect();
    assert_eq!(held, owned);
}
