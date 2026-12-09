use super::*;

fn named(label: &str, children: &[u64]) -> Node {
    let mut node = parent(Role::Group, children);
    node.set_label(label);
    node
}

#[test]
fn a_node_sent_unchanged_still_claims_its_children() {
    // An update's nodes each claim their children, those sent as they were too, so the tree the
    // graft keeps is the one its check looked at: 3 is 2's again here, and 4 is 3's, which
    // a graft that skipped 2 left a loop of, 3 and 4 each other's, sent whole on a resend.
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, named("one", &[2, 4])),
                    (2, named("two", &[3])),
                    (3, named("three", &[])),
                    (4, named("four", &[])),
                ],
                Some(1),
                1,
            ),
            &[],
        )
        .expect("a tree");
    graft
        .update(update(vec![(4, named("four", &[3]))], None, 1), &[])
        .expect("3 moves under 4");
    graft
        .update(
            update(
                vec![
                    (2, named("two", &[3])),
                    (3, named("three", &[4])),
                    (1, named("one", &[2])),
                ],
                None,
                1,
            ),
            &[],
        )
        .expect("3 back under 2, which is sent unchanged, and 4 under 3");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    let labels: Vec<String> = walked(tree)
        .iter()
        .filter_map(|node| node.label())
        .collect();
    assert_eq!(labels.len(), 4, "each node once: {labels:?}");
    let four = labelled_in(tree, "four");
    let three = four.parent().expect("4 has a parent");
    assert_eq!(three.label().as_deref(), Some("three"));
    assert_eq!(
        three.parent().and_then(|two| two.label()).as_deref(),
        Some("two")
    );
}
