use super::*;

/// One person drags a card with a sub-card into a column, then removes that column, card and all.
/// Before either edit is sent, someone else's removal of the column arrives: the drag now goes
/// nowhere, so the card is back where it was, and its sub-card with it.
#[test]
fn a_card_whose_waiting_move_a_peer_undid_keeps_what_was_in_it() {
    let node = |name: &str, children: Vec<Node>| Node {
        name: name.to_owned(),
        children: children.into_iter().collect(),
    };
    let card = node("card", vec![node("sub-card", Vec::new())]);
    let mut confirmed = Document::new(&node(
        "board",
        vec![node("todo", vec![card]), node("done", Vec::new())],
    ));
    let root = confirmed.root();
    let (todo, done) = (&root.children[0], root.children[1].id);
    let card = todo.children[0].id;
    let remove = Edit::from(Change::remove(done));
    let local = [
        Edit::from(Node::CHILDREN.move_into(done, Anchor::End, card)),
        remove.clone(),
    ];
    let mut visible = confirmed.clone();
    for edit in &local {
        visible.apply(edit);
    }

    visible.rebase(&mut confirmed, &remove, &local, &mut Vec::new());

    let mut rebuilt = confirmed.clone();
    for edit in &local {
        rebuilt.apply(edit);
    }
    assert_eq!(visible, rebuilt);
    let held = visible.read::<Node>(card).expect("the card is back");
    assert_eq!(held.children[0].name, "sub-card");
}
