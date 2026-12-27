use super::*;

/// A folder type, which takes children, known to the stack while the test runs.
const FOLDERS: [(&str, &str); 1] = [(
    "folders.json",
    r#"{"id": "test.folders", "name": "Folders", "version": "0.1.0", "entry_point": "folders.wasm",
        "block_types": {"folder": {"id": "00000000-0000-0000-0000-00000000000b",
            "display_name": "Folder", "icon": "\ue0cc", "color": [0, 0, 0],
            "children": {"add": true},
            "module": "folder_types.wasm"}}}"#,
)];

/// A deleted block goes back into the folder it was deleted from only while the account may
/// edit that folder, as `be_host_stack::access` says under any simulated access: at View, Restore
/// neither sets the block's parent to it nor queues a move into it.
#[test]
fn restore_does_not_put_a_block_back_into_a_container_the_account_may_only_view() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let _folders = be_host_staged::install_for_testing(&FOLDERS);
    let folder_type = Uuid::from_u128(0xb);
    let folder = Uuid::new_v4();
    be_host_stack::create(
        folder,
        folder_type,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Viewed folder"),
        None,
        false,
    );
    let deleted = |name: &str| {
        let block = Uuid::new_v4();
        let mut metadata = be_block_content::BlockMetadata::named(name);
        metadata.insert(
            &be_block_content::DELETED_FROM,
            &be_block_content::DeletedFrom::Block(folder),
        );
        be_host_stack::create(
            block,
            Uuid::from_u128(0xa),
            BlockParent::Detached,
            metadata,
            None,
            false,
        );
        block
    };
    let (kept_out, put_back) = (deleted("Kept out"), deleted("Put back"));
    be_host_stack::wait_until("the blocks are listed, editable", |_| {
        [folder, kept_out, put_back]
            .iter()
            .all(|block| be_host_stack::access(*block).can_edit())
            .then_some(())
    });
    let mut transfers = Transfers::default();
    let mut host = Typed::default();

    be_host_stack::simulate_access(folder, Some(Access::View));
    transfers.restore_root(&mut host, Change::own(), kept_out);
    assert!(transfers.is_empty(), "no move into the folder is queued");
    assert_eq!(
        be_host_stack::node(kept_out).and_then(|node| node.parent),
        Some(BlockParent::Detached),
        "its parent is not set to the folder"
    );

    be_host_stack::forget_simulated_access();
    transfers.restore_root(&mut host, Change::own(), put_back);
    assert!(
        transfers.blocks().any(|block| block == folder),
        "where the account may edit the folder, the block goes back into it"
    );
}
