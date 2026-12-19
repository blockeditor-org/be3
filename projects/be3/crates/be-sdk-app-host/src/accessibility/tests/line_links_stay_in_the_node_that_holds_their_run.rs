use super::*;

#[test]
fn line_links_stay_in_the_node_that_holds_their_run() {
    // A line link onwards to a run under another node leaves the text AccessKit walks: it
    // panics finding where a range over the first input ends. Such a link is left out.
    let mut onwards = run("ab");
    onwards.set_next_on_line(NodeId(5));
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[2, 4])),
                    (2, input("One", &[3], 1)),
                    (3, onwards),
                    (4, input("Two", &[5], 1)),
                    (5, run("cd")),
                ],
                Some(1),
                1,
            ),
            &[],
        )
        .expect("two inputs are a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    let one = labelled_in(tree, "One");
    let mut range = one.document_range();
    range.set_end(one.document_start().forward_to_line_end());
    assert_eq!(range.text(), "ab", "the line ends in the first input");
}
