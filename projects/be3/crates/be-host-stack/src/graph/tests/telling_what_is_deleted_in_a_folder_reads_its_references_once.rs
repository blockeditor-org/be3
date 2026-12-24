use super::*;

/// Listing a folder tells of each of its children whether it is deleted.
#[test]
fn telling_what_is_deleted_in_a_folder_reads_its_references_once() {
    const CHILDREN: u128 = 1_000;
    let folder = Uuid::from_u128(1);
    let children: Vec<Uuid> = (2..2 + CHILDREN).map(Uuid::from_u128).collect();
    let mut graph = Graph::default();
    let mut nodes = vec![Node {
        references: Some(children[1..].to_vec()),
        ..node(folder)
    }];
    nodes.extend(children.iter().map(|child| Node {
        parent: Some(BlockParent::Block(folder)),
        ..node(*child)
    }));
    for node in nodes {
        graph.change(node);
    }

    super::super::REFERENCES_GATHERED.set(0);
    let mut deletions = graph.deletions();
    let deleted: Vec<Uuid> = children
        .iter()
        .filter_map(|child| deletions.root(*child))
        .collect();

    assert_eq!(deleted, [children[0]]);
    assert_eq!(super::super::REFERENCES_GATHERED.get(), children.len() - 1);
}
