use super::*;
use be_type_workspace::FolderContent;

use be_block_content::ChildChange;

fn listed(shared: &Shared, folder: Uuid) -> Vec<Uuid> {
    shared
        .graph
        .get(folder)
        .map(|node| node.contents())
        .unwrap_or_default()
}

#[test]
fn a_child_reordered_in_a_folder_is_listed_in_its_new_place() {
    let harness = Harness::start();
    harness.connect();
    let folder = Uuid::new_v4();
    let children = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    create(
        folder,
        FolderContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    for child in children {
        create(
            child,
            CounterContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Block(folder),
            be_block_content::BlockMetadata::default(),
            None,
            false,
        );
    }
    wait_until("knew the folder's type", |_| {
        is_known(FolderContent::CONTENT_TYPE)
    });
    for child in children {
        assert!(made(change_child(
            folder,
            FolderContent::CONTENT_TYPE,
            ChildChange::Add(child)
        )));
    }
    let [first, second, third] = children;
    wait_until(
        "listed the children in the order they were added",
        |shared| listed(shared, folder) == [first, second, third],
    );

    let reorder = |block, after| {
        change_child(
            folder,
            FolderContent::CONTENT_TYPE,
            ChildChange::Reorder { block, after },
        )
    };
    // As the reorder is answered: an undo right after it finds the new order.
    let now = || crate::node(folder).map(|node| node.contents());
    for _ in 0..20 {
        assert!(made(reorder(third, None)));
        assert_eq!(now(), Some(vec![third, first, second]));
        assert!(made(reorder(third, Some(second))));
        assert_eq!(now(), Some(vec![first, second, third]));
    }
}
