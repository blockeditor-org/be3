use super::*;

fn nodes_sent(graft: &mut Graft, nodes: Vec<(u64, Node)>) -> usize {
    graft
        .update(update(nodes, None, 1), &[])
        .expect("the update is a tree");
    graft
        .grafted(placing(None, Vec2::ZERO), false, false)
        .nodes
        .len()
}

/// Every row is a label over two runs, the first linked to the second, as text on two lines is.
#[test]
fn a_row_added_to_a_long_list_sends_the_row_and_the_list() {
    const ROWS: u64 = 1_000;
    let row = |id: u64| {
        let mut first = run("one ");
        first.set_next_on_line(NodeId(id + 2));
        let mut second = run("two");
        second.set_previous_on_line(NodeId(id + 1));
        [
            (id, parent(Role::Label, &[id + 1, id + 2])),
            (id + 1, first),
            (id + 2, second),
        ]
    };
    let rows: Vec<u64> = (1..=ROWS).map(|row| row * 10).collect();
    let mut nodes = vec![(1, parent(Role::Document, &rows))];
    nodes.extend(rows.iter().flat_map(|id| row(*id)));
    let mut graft = Graft::new(3);
    graft
        .update(update(nodes, Some(1), 1), &[])
        .expect("the update is a tree");
    let sent = graft.grafted(placing(None, Vec2::ZERO), false, false);
    assert_eq!(
        sent.nodes.len() as u64,
        3 * ROWS + 2,
        "the pane, the list and all"
    );

    let mut listed = vec![5];
    listed.extend(&rows);
    let mut added = vec![(1, parent(Role::Document, &listed))];
    added.extend(row(5));
    assert_eq!(nodes_sent(&mut graft, added), 4, "a row added at the start");

    let last = *rows.last().expect("there are rows");
    let grown = vec![
        (last, parent(Role::Label, &[last + 1, last + 2, last + 3])),
        (last + 3, run("three")),
    ];
    assert_eq!(nodes_sent(&mut graft, grown), 2, "a run added to a row");

    listed.remove(0);
    let removed = vec![(1, parent(Role::Document, &listed))];
    assert_eq!(nodes_sent(&mut graft, removed), 1, "a row taken out");

    listed.reverse();
    let turned = vec![(1, parent(Role::Document, &listed))];
    assert_eq!(nodes_sent(&mut graft, turned), 1, "the rows turned around");
}
