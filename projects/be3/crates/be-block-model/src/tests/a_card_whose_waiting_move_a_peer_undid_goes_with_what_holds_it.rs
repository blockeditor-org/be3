use super::*;

/// One person drags a card nested three deep out into a column, then drags the card that held it
/// all into another column and removes that one. Before any of it is sent, someone else's removal
/// of the first column arrives: the nested card now never left, so it goes with the rest.
#[test]
fn a_card_whose_waiting_move_a_peer_undid_goes_with_what_holds_it() {
    let node = |name: &str, children: Vec<Node>| Node {
        name: name.to_owned(),
        children: children.into_iter().collect(),
    };
    let inner = node("second", vec![node("third", Vec::new())]);
    let card = node("card", vec![node("first", vec![inner])]);
    let mut confirmed = Document::new(&node(
        "board",
        vec![
            node("todo", vec![card]),
            node("kept", Vec::new()),
            node("dropped", Vec::new()),
        ],
    ));
    let root = confirmed.root();
    let (kept, dropped) = (root.children[1].id, root.children[2].id);
    let card = &root.children[0].children[0];
    let nested = card.children[0].children[0].children[0].id;
    let local = [
        Edit::from(Node::CHILDREN.move_into(kept, Anchor::End, nested)),
        Edit::from(Node::CHILDREN.move_into(dropped, Anchor::End, card.id)),
        Edit::from(Change::remove(dropped)),
    ];
    let mut visible = confirmed.clone();
    for edit in &local {
        visible.apply(edit);
    }
    assert!(visible.tree().contains(nested));

    let incoming = Edit::from(Change::remove(kept));
    visible.rebase(&mut confirmed, &incoming, &local, &mut Vec::new());

    let mut rebuilt = confirmed.clone();
    for edit in &local {
        rebuilt.apply(edit);
    }
    assert_eq!(visible, rebuilt);
    assert!(!visible.tree().contains(nested));
}
