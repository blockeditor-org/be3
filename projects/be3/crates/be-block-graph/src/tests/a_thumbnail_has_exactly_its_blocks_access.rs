use super::*;

#[test]
fn a_thumbnail_has_exactly_its_blocks_access() {
    let owner = ACCOUNTS[0];
    let editor = ACCOUNTS[1];
    let viewer = ACCOUNTS[2];
    let shared = ACCOUNTS[3];
    let folder = id(1);
    let note = id(2);
    let thumbnail = id(3);
    let secret = id(4);
    let secret_thumbnail = id(5);
    let mut graph = BlockGraph::new();
    graph
        .insert(folder, BlockNode::new(TYPE, owner, BlockParent::Root))
        .unwrap();
    graph
        .insert(
            note,
            BlockNode::new(TYPE, owner, BlockParent::Block(folder)),
        )
        .unwrap();
    graph
        .insert(
            thumbnail,
            BlockNode::new(THUMBNAIL_TYPE, editor, BlockParent::Block(note)),
        )
        .unwrap();
    let mut owner_only = BlockNode::new(TYPE, owner, BlockParent::Block(folder));
    owner_only.owner_only = true;
    graph.insert(secret, owner_only).unwrap();
    graph
        .insert(
            secret_thumbnail,
            BlockNode::new(THUMBNAIL_TYPE, owner, BlockParent::Block(secret)),
        )
        .unwrap();
    graph.set_references(folder, &[note, secret]).unwrap();
    graph.grant(folder, editor, Access::Edit).unwrap();
    graph.grant(folder, viewer, Access::View).unwrap();
    graph.grant(note, shared, Access::View).unwrap();
    graph.grant(thumbnail, viewer, Access::Manage).unwrap();

    assert_eq!(graph.inherited(thumbnail, owner), Access::Manage);
    assert_eq!(
        graph.inherited(thumbnail, editor),
        Access::Edit,
        "drawing the thumbnail raised its author above the block it shows"
    );
    assert_eq!(
        graph.inherited(thumbnail, viewer),
        Access::View,
        "a grant on the thumbnail raised it"
    );
    assert_eq!(
        graph.inherited(thumbnail, shared),
        Access::View,
        "a block shared alone did not share its thumbnail"
    );
    assert_eq!(graph.inherited(secret_thumbnail, owner), Access::Manage);
    for account in [editor, viewer, shared] {
        assert!(
            !graph.inherited(secret_thumbnail, account).can_view(),
            "an owner-only block's thumbnail was readable by another"
        );
    }
    assert!(!graph.get(thumbnail).unwrap().sets_access());
    assert!(graph.get(thumbnail).unwrap().takes_parent_access());
    assert!(held_by_metadata(THUMBNAIL_TYPE));
    assert!(!held_by_metadata(TYPE));
}
