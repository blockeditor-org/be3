use super::*;

#[test]
fn a_range_over_runs_that_moved_is_let_go() {
    // A screen reader may keep a range over runs it read, which AccessKit takes back while its
    // ends are runs, wherever they are now: a run moved to another input would leave the range
    // spanning two texts. Moved under another parent, a run is a new node to the host.
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[2, 4])),
                    (2, input("One", &[3, 6], 1)),
                    (3, run("ab")),
                    (6, run("cd")),
                    (4, input("Two", &[5], 1)),
                    (5, run("ef")),
                ],
                Some(1),
                1,
            ),
            &[],
        )
        .expect("two inputs are a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    let held = labelled_in(tree, "One").document_range().downgrade();
    graft
        .update(
            update(
                vec![(2, input("One", &[6], 1)), (4, input("Two", &[5, 3], 1))],
                None,
                1,
            ),
            &[],
        )
        .expect("a run moved to the other input is a tree");
    let tree = consumer.take(&mut graft);
    assert!(
        held.upgrade(tree.state()).is_none(),
        "a range over a run that moved is let go"
    );
    assert_eq!(labelled_in(tree, "Two").document_range().text(), "efab");
}
