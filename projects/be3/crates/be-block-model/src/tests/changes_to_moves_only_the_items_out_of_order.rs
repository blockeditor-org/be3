use super::*;

/// Of a list's items, those already in the order wanted stay where they are: one item moved
/// from the front to the end is one move.
#[test]
fn changes_to_moves_only_the_items_out_of_order() {
    let mut cases = Cases(0x2f6b_1c0d_8e3a_5b47);
    let items: Vec<(ObjectId, Branch)> = (0..6)
        .map(|at| {
            (
                cases.id(),
                Branch {
                    label: at.to_string(),
                    ..Branch::default()
                },
            )
        })
        .collect();
    let document = Document::new(&Everything {
        items: List::with_ids(items.clone()),
        ..Everything::default()
    });
    let mut moved = items.clone();
    moved.rotate_left(1);
    let wanted = Document::new(&Everything {
        items: List::with_ids(moved),
        ..Everything::default()
    });
    let changes = document.changes_to(&wanted);
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert!(matches!(changes[0], Change::Move { object, .. } if object == items[0].0));
    assert_eq!(changed_to(&document, &wanted).root(), wanted.root());
}
