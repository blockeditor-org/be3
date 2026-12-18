use super::*;

/// A list (1) of two items (2, 3), each with a label (4, 5).
fn held() -> Graft {
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::List, &[2, 3])),
                    (2, parent(Role::ListItem, &[4])),
                    (3, parent(Role::ListItem, &[5])),
                    (4, labelled(Role::Label, "Milk")),
                    (5, labelled(Role::Label, "Eggs")),
                ],
                Some(1),
                1,
            ),
            &[],
        )
        .expect("the first update is a tree");
    graft
}

#[test]
fn an_invalid_tree_update_is_refused_and_the_tree_kept() {
    let refused: Vec<(&str, TreeUpdate, InvalidTree)> = vec![
        (
            "a first update without a root",
            update(vec![(1, parent(Role::List, &[]))], None, 1),
            InvalidTree::NoRoot,
        ),
        (
            "a child listed twice by one parent",
            update(vec![(1, parent(Role::List, &[2, 3, 2]))], None, 1),
            InvalidTree::TwoParents {
                child: NodeId(2),
                parents: [NodeId(1), NodeId(1)],
            },
        ),
        (
            "a cycle",
            update(
                vec![
                    (1, parent(Role::List, &[3])),
                    (2, parent(Role::ListItem, &[4, 6])),
                    (6, parent(Role::Group, &[2])),
                ],
                None,
                1,
            ),
            InvalidTree::Cycle(NodeId(6)),
        ),
        (
            "the root as a child",
            update(vec![(4, parent(Role::Label, &[1]))], None, 1),
            InvalidTree::RootIsAChild { parent: NodeId(4) },
        ),
        (
            "a focus outside the tree",
            update(vec![], None, 9),
            InvalidTree::Focus(NodeId(9)),
        ),
        (
            "a focus the update cuts off",
            update(vec![(1, parent(Role::List, &[3]))], None, 4),
            InvalidTree::Focus(NodeId(4)),
        ),
        (
            "a text run without a value",
            update(
                vec![
                    (4, parent(Role::Label, &[7])),
                    (7, Node::new(Role::TextRun)),
                ],
                None,
                1,
            ),
            InvalidTree::Text {
                node: NodeId(7),
                problem: "is a text run without a value",
            },
        ),
        (
            "a text run holding another",
            update(
                vec![
                    (4, parent(Role::Document, &[7, 9])),
                    (7, {
                        let mut holder = run("ab");
                        holder.set_children(vec![NodeId(8)]);
                        holder.set_next_on_line(NodeId(8));
                        holder
                    }),
                    (8, run("cd")),
                    (9, run("ef")),
                ],
                None,
                1,
            ),
            InvalidTree::Text {
                node: NodeId(7),
                problem: "is a text run with children",
            },
        ),
        (
            "character lengths that miss the value",
            update(
                vec![
                    (4, parent(Role::Label, &[7])),
                    (7, {
                        let mut milk = run("Milk");
                        milk.set_character_lengths(vec![1, 1]);
                        milk
                    }),
                ],
                None,
                1,
            ),
            InvalidTree::Text {
                node: NodeId(7),
                problem: "has character lengths that do not add up to its value",
            },
        ),
    ];
    for (case, bad, why) in refused {
        let first = why == InvalidTree::NoRoot;
        let mut graft = match first {
            true => Graft::new(6),
            false => held(),
        };
        assert_eq!(graft.update(bad, &[]), Err(why), "{case} is refused");
        if !first {
            let mut consumer = Consumer::new();
            let tree = consumer.take(&mut graft);
            labelled_in(tree, "Milk");
            labelled_in(tree, "Eggs");
        }
    }

    // A child never defined, and a node neither in the tree nor anyone's child, are left out
    // rather than refused, for now (projects/be3/plans/backlog.md, §51): what is sent is a tree still.
    let mut graft = held();
    graft
        .update(
            update(
                vec![
                    (2, parent(Role::ListItem, &[4, 9])),
                    (8, labelled(Role::Label, "Loose")),
                ],
                None,
                1,
            ),
            &[],
        )
        .expect("a dangling child and a loose node are left out");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    assert!(
        walked(tree)
            .iter()
            .all(|node| node.label().as_deref() != Some("Loose")),
        "the loose node is left out, and AccessKit takes what is sent"
    );

    // A child taken by a node the update defines from a parent it leaves as it is, which still
    // lists it, is the new parent's alone, as AccessKit takes it.
    let mut graft = held();
    graft
        .update(
            update(vec![(2, parent(Role::ListItem, &[4, 5]))], None, 1),
            &[],
        )
        .expect("a child taken from a parent the update leaves is a tree");
    let grafted = graft.grafted(placing(Some("List"), Vec2::ZERO), true, true);
    let (eggs, _) = sent(&grafted, "Eggs").expect("the child is sent");
    let parents: Vec<NodeId> = grafted
        .nodes
        .iter()
        .filter(|(_, node)| node.children().contains(&eggs))
        .map(|(id, _)| *id)
        .collect();
    assert_eq!(parents.len(), 1, "one parent lists the child");

    // A child moved from one parent to another in the same update, and what it cuts off, are
    // a tree.
    let mut graft = held();
    graft
        .update(
            update(
                vec![
                    (2, parent(Role::ListItem, &[4, 5])),
                    (3, parent(Role::ListItem, &[])),
                ],
                None,
                5,
            ),
            &[],
        )
        .expect("a move within one update is a tree");
    graft
        .update(update(vec![(1, parent(Role::List, &[2]))], None, 4), &[])
        .expect("an update that cuts a node off is a tree");
    let grafted = graft.grafted(placing(Some("List"), Vec2::ZERO), true, true);
    assert_eq!(
        grafted.nodes.len(),
        5,
        "the pane, the list, its item and both labels: the cut off item is let go"
    );
}
