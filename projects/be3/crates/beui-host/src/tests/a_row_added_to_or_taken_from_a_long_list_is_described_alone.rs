use std::collections::BTreeMap;

use accesskit::{Affine, Node, NodeId as AccessNodeId, TreeUpdate};

use super::*;
use crate::primitives::*;
use crate::reactive::*;

const TALL: Vec2 = Vec2::new(400.0, 40_000.0);

/// Keeps what a frame sends in `held`, and answers which of its nodes were new, with how many it
/// described and looked at. Whatever else is sent may only be elsewhere or hold others than before.
fn frame(harness: &mut Harness, held: &mut BTreeMap<AccessNodeId, Node>) -> [usize; 3] {
    let update: TreeUpdate = harness.frame(Vec::new()).accessibility_tree("Test", TALL);
    let mut new = 0;
    for (id, node) in update.nodes {
        match held.insert(id, node.clone()) {
            None => new += 1,
            Some(before) => assert_eq!(content(before), content(node)),
        }
    }
    let work = harness.document().performance().latest().work;
    [new, work.described_nodes, work.walked_nodes]
}

/// `node` wherever it is, whatever it holds.
fn content(mut node: Node) -> Node {
    node.set_transform(Affine::IDENTITY);
    node.set_children(Vec::new());
    node
}

/// What a row put on top of `rows`, one taken from there, one put at the end and one taken from
/// there each cost.
fn changed_among(rows: usize) -> [[usize; 3]; 4] {
    let listed = create_signal((0..rows).collect::<Vec<usize>>());
    let document = build_node(move || {
        view! {
            <Frame @test_id="list">
                <List spacing=0.0>
                    <ForEach value={listed}>|row: usize|
                        <Frame @test_id={format!("row.{row}")} height=20.0>
                            <Text>{format!("row {row}")}</Text>
                        </Frame>
                    </ForEach>
                </List>
            </Frame>
        }
    });
    let mut harness = Harness::sized(document, TALL);
    let mut held = BTreeMap::new();
    let first = frame(&mut harness, &mut held);
    assert!(first[0] > 2 * rows, "each row and its text are nodes");
    frame(&mut harness, &mut held);
    let mut change = |change: &dyn Fn(&mut Vec<usize>)| {
        listed.update(|rows| change(rows));
        frame(&mut harness, &mut held)
    };
    [
        change(&|listed| listed.insert(0, rows)),
        change(&|listed| _ = listed.remove(0)),
        change(&|listed| listed.push(rows + 1)),
        change(&|listed| _ = listed.pop()),
    ]
}

#[test]
fn a_row_added_to_or_taken_from_a_long_list_is_described_alone() {
    let _root = crate::reactive::RootScope::new();
    let few = changed_among(50);
    let many = changed_among(500);
    for [on_top, from_top, at_end, from_end] in [few, many] {
        assert_eq!(on_top[..2], [2, 2], "the row and its text, not those moved");
        assert_eq!(from_top[..2], [0, 0], "nothing is described of those moved");
        assert_eq!(at_end[..2], [2, 2]);
        assert_eq!(from_end[..2], [0, 0]);
    }
    assert_eq!(
        few[2..],
        many[2..],
        "rows that stay where they are are not looked at"
    );
}
