use super::*;

/// A root over `count` groups side by side, each over a run, as the first update.
fn flat(count: u64) -> Graft {
    let mut nodes = vec![(1, parent(Role::Group, &(2..count + 2).collect::<Vec<_>>()))];
    for id in 2..count + 2 {
        nodes.push((id, parent(Role::Group, &[id + count])));
        nodes.push((id + count, run("x")));
    }
    let mut graft = Graft::new(6);
    graft
        .update(update(nodes, Some(1), 1), &[])
        .expect("groups side by side are a tree");
    graft
}

#[test]
fn many_nodes_moved_at_once_are_renumbered_in_linear_time() {
    // Runs under a node given another parent are renumbered in one walk that passes each node
    // once, and only once the update is known not to be too deep: chaining many groups, each
    // moved under the one before, neither walks each one's whole chain nor renumbers a tree
    // that is then refused.
    let count = 8_000;
    let mut graft = flat(count);
    let started = std::time::Instant::now();
    let mut chained = vec![(1, parent(Role::Group, &[2]))];
    chained.extend((2..count + 2).map(|id| {
        let next = if id + 1 < count + 2 {
            vec![id + count, id + 1]
        } else {
            vec![id + count]
        };
        (id, parent(Role::Group, &next))
    }));
    assert_eq!(
        graft.update(update(chained, None, 1), &[]),
        Err(InvalidTree::TooDeep { limit: MAX_DEPTH })
    );
    let chaining = started.elapsed();

    // A shallow move of every run at once, each to the group after its own.
    let mut graft = flat(count);
    let started = std::time::Instant::now();
    let moved: Vec<(u64, Node)> = (2..count + 2)
        .map(|id| {
            let run = if id == 2 {
                count + 1 + count
            } else {
                id + count - 1
            };
            (id, parent(Role::Group, &[run]))
        })
        .collect();
    graft
        .update(update(moved, None, 1), &[])
        .expect("every run moved to the next group is a tree");
    let grafted = graft.grafted(placing(None, Vec2::ZERO), true, true);
    let moving = started.elapsed();
    assert_eq!(
        grafted.nodes.len() as u64,
        2 * count + 2,
        "the pane and every node"
    );
    for (what, took) in [("chaining", chaining), ("moving", moving)] {
        assert!(
            took < std::time::Duration::from_secs(2),
            "{what} {count} groups takes {took:?}"
        );
    }
}
