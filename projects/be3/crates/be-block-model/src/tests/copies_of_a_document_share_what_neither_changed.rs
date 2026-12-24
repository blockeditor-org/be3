use super::*;
use crate::{Fields, Object};

/// The indexes of the fields `one` and `other` each hold a value of their own for.
fn apart(one: &Fields, other: &Fields) -> Vec<usize> {
    assert_eq!(one.len(), other.len());
    (0..one.len())
        .filter(|index| !std::ptr::eq(&one[*index], &other[*index]))
        .collect()
}

/// A document's editor and its replica hold several copies of it, which share what neither
/// changed; and the objects of a list it loads share the fields still blank.
#[test]
fn copies_of_a_document_share_what_neither_changed() {
    let (saved, first) = todo_column(&["", "", ""]);
    let loaded = Document::<Board>::from_bytes(&saved.to_bytes()).expect("the bytes decode");
    let cards: Vec<&Object> = loaded
        .tree()
        .list_ids(Column::CARDS.of(first))
        .into_iter()
        .map(|id| loaded.tree().object(id).expect("the card is held"))
        .collect();
    assert_eq!(cards.len(), 3);
    for card in &cards {
        assert_eq!(apart(card.fields(), cards[0].fields()), []);
    }

    // How many fields of a document are not the ones `loaded` holds.
    let own = |document: &Document<Board>| -> usize {
        document
            .tree()
            .objects()
            .iter()
            .map(|(id, object)| {
                let held = loaded.tree().object(*id).expect("the object is held");
                apart(object.fields(), held.fields()).len()
            })
            .sum()
    };
    let ids = loaded.tree().list_ids(Column::CARDS.of(first));
    let after = |card: usize, text: &str| {
        let mut edited = loaded.clone();
        edited.apply(&Card::TEXT.set(ids[card], &text.to_owned()).into());
        edited
    };
    assert_eq!(own(&loaded.clone()), 0);
    let ours = after(0, "Ours");
    assert_eq!(own(&ours), 1, "an edit");

    let edit: Edit = Card::TEXT.set(ids[0], &"Undone".to_owned()).into();
    let undo = ours.step(&edit).expect("the edit changes the card").undo();
    let mut undone = ours.clone();
    undone.apply(&edit);
    undone.apply(&undo);
    assert_eq!(own(&undone), 1, "an undo");

    let (merged, conflicts) = Document::merge(&loaded, &ours, &after(1, "Theirs"));
    assert_eq!(conflicts, 0);
    assert_eq!(own(&merged), 2, "a merge");
}
