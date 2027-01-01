use std::collections::BTreeSet;

use super::*;

/// One person drags a card nested three deep out into a column, then drags the card that held it
/// all into another column and removes that one. Before any of it is sent, someone else's removal
/// of the first column arrives: the nested card now never left, so it goes with the rest if the
/// removal names it, and keeps the column there if not.
#[test]
fn a_card_whose_waiting_move_a_peer_undid_goes_with_what_holds_it() {
    let node = |name: &str, children: Vec<Node>| Node {
        name: name.to_owned(),
        children: children.into_iter().collect(),
    };
    let inner = node("second", vec![node("third", Vec::new())]);
    let card = node("card", vec![node("first", vec![inner])]);
    let confirmed = Document::new(&node(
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
    let first = &card.children[0];
    let nested = first.children[0].children[0].id;
    let mut held = BTreeSet::from([card.id, first.id, first.children[0].id]);
    let local = |held| {
        [
            Edit::from(Node::CHILDREN.move_into(kept, Anchor::End, nested)),
            Edit::from(Node::CHILDREN.move_into(dropped, Anchor::End, card.id)),
            Edit::from(Change::Remove {
                object: dropped,
                held,
            }),
        ]
    };
    let without = local(held.clone());
    held.insert(nested);
    let with = local(held);

    for (local, goes) in [(with, true), (without, false)] {
        let mut confirmed = confirmed.clone();
        let mut visible = confirmed.clone();
        for edit in &local {
            visible.apply(edit);
        }
        assert!(visible.tree().contains(nested));
        assert!(!visible.tree().contains(dropped));

        let incoming = Edit::from(Change::remove(kept));
        visible.rebase(&mut confirmed, &incoming, &local, &mut Vec::new());

        let mut rebuilt = confirmed.clone();
        for edit in &local {
            rebuilt.apply(edit);
        }
        assert_eq!(visible, rebuilt);
        assert_eq!(visible.tree().contains(nested), !goes);
        assert_eq!(visible.tree().contains(dropped), !goes);
    }
}
