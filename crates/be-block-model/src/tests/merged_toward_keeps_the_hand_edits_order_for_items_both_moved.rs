use super::*;

fn listed(ids: &[ObjectId], names: &[&str]) -> Everything {
    let by_name = |name: &str| {
        let at = ["A", "B", "C", "X", "Y"]
            .iter()
            .position(|held| *held == name)
            .unwrap();
        (
            ids[at],
            Branch {
                label: name.to_owned(),
                ..Branch::default()
            },
        )
    };
    Everything {
        items: List::with_ids(names.iter().map(|name| by_name(name))),
        ..Everything::default()
    }
}

fn labels(document: &Document<Everything>) -> Vec<String> {
    document
        .root()
        .items
        .iter()
        .map(|item| item.value.label.clone())
        .collect()
}

/// Items both the hand edit and the live document moved go where the hand edit put them, in
/// its order: one placed by it anchors the next.
#[test]
fn merged_toward_keeps_the_hand_edits_order_for_items_both_moved() {
    let mut cases = Cases(0x1b5e_44a0_c3d2_9f71);
    let ids: Vec<ObjectId> = (0..5).map(|_| cases.id()).collect();
    let base = Document::new(&listed(&ids, &["A", "B", "C", "X", "Y"]));
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let mut live = base.clone();
    live.apply(&Edit(live.changes_to(&Document::new(&listed(
        &ids,
        &["A", "Y", "B", "X", "C"],
    )))));
    let wanted = Document::new(&listed(&ids, &["Y", "X", "A", "B", "C"]));
    let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
    let order = labels(&merged);
    let at = |name: &str| order.iter().position(|label| label == name).unwrap();
    assert!(at("Y") < at("X") && at("X") < at("A"), "{order:?}");
}
