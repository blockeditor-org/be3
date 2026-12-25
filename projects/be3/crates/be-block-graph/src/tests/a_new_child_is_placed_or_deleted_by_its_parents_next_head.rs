use super::*;

#[test]
fn a_new_child_is_placed_or_deleted_by_its_parents_next_head() {
    let head = |name: &[u8]| CommitId::from_hash(Hash::of(name));
    let mut graph = graph(&[(1, BlockParent::Root), (2, BlockParent::Root)]);
    let new = || BlockNode::new(TYPE, AUTHOR, BlockParent::Block(id(1)));
    for before in [None, Some(head(b"first"))] {
        if let Some(before) = before {
            graph.set_head(id(1), before).unwrap();
        }
        for (child, listed) in [(3, true), (4, false)] {
            graph.insert(id(child), new()).unwrap();
            assert!(graph.is_live(id(child)), "its parent lists it by and by");
            assert_eq!(graph.unplaced(id(1)).contains(&id(child)), true);
            if listed {
                graph.set_references(id(1), &[id(child)]).unwrap();
            }
        }
        assert!(graph.deleted_roots().is_empty());

        graph.set_references(id(1), &[]).unwrap();
        assert_eq!(
            graph.deleted_roots(),
            [id(3)],
            "it was listed, then dropped"
        );
        graph.set_references(id(1), &[id(3)]).unwrap();
        graph
            .set_head(id(1), head(&[u8::from(before.is_some())]))
            .unwrap();
        assert_eq!(graph.deleted_roots(), [id(4)], "the next head lacks it");

        graph.set_parent(id(4), BlockParent::Block(id(2))).unwrap();
        assert!(graph.is_live(id(4)), "it waits for its new parent");
        graph.set_parent(id(3), BlockParent::Block(id(2))).unwrap();
        graph.set_parent(id(3), BlockParent::Block(id(1))).unwrap();
        assert!(
            graph.unplaced(id(1)).is_empty(),
            "its parent lists it still"
        );
        graph.remove(id(3));
        graph.remove(id(4));
        graph.set_references(id(1), &[]).unwrap();
    }
}
