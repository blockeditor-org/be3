use super::*;

/// The run at either end of a line is in a group of its own, which an update takes it from: a
/// link kept to a run no longer held would name a node its reader does not have.
#[test]
fn line_links_go_with_the_run_they_name() {
    let mut middle = run("b");
    middle.set_previous_on_line(NodeId(5));
    middle.set_next_on_line(NodeId(6));
    let nodes = vec![
        (1, parent(Role::Document, &[2, 3, 4])),
        (2, parent(Role::Group, &[5])),
        (3, middle),
        (4, parent(Role::Group, &[6])),
        (5, run("a")),
        (6, run("c")),
    ];
    let mut graft = Graft::new(3);
    graft
        .update(update(nodes, Some(1), 1), &[])
        .expect("the update is a tree");
    let mut consumer = Consumer::new();
    let mut links = |graft: &mut Graft| {
        let walked = walked(consumer.take(graft))
            .into_iter()
            .map(|node| node.data().clone())
            .find(|node| node.value() == Some("b"))
            .expect("the run is held");
        (walked.previous_on_line(), walked.next_on_line())
    };
    let (previous, next) = links(&mut graft);
    assert!(previous.is_some() && next.is_some());

    for (group, left) in [(2, (None, next)), (4, (None, None))] {
        let emptied = vec![(group, parent(Role::Group, &[]))];
        graft
            .update(update(emptied, None, 1), &[])
            .expect("the update is a tree");
        assert_eq!(links(&mut graft), left);
    }
}
