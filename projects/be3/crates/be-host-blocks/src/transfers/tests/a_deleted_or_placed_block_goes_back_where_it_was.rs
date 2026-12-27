use super::*;

/// A delete is taken back into its place among a folder's files, or at the root, and made again;
/// a link and a block placed are taken away again.
#[test]
fn a_deleted_or_placed_block_goes_back_where_it_was() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let _folders = folders_reorder();
    let files = folder("Files");
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let notes = [(); 3].map(|()| note_in(files, &mut transfers, &mut host));
    let top = folder("Top");
    let linked = block_of(NOTE, "Linked", BlockParent::Root);
    let id = Uuid::from_u128;
    for (block, command) in [
        (notes[1], deleting(id(1), NOTE, BlockParent::Block(files))),
        (
            top,
            deleting(id(2), FolderContent::CONTENT_TYPE, BlockParent::Root),
        ),
        (
            linked,
            placing(id(3), NOTE, BlockParent::Block(files), true),
        ),
    ] {
        transfers.queue(&mut host, EDITOR, block, command);
        step_until(&mut transfers, &mut host, "did it", str::is_empty);
    }
    let deleted = |undone: bool| {
        let top_now = match undone {
            true => BlockParent::Root,
            false => BlockParent::Detached,
        };
        assert_eq!(parent_now(top), Some(top_now));
        assert_eq!(parent_now(linked), Some(BlockParent::Root));
        match undone {
            true => wait_lists(files, &notes),
            false => wait_lists(files, &[notes[0], notes[2], linked]),
        }
    };
    deleted(false);
    let ids = [id(1), id(2), id(3)];
    step_changes(&ids, true, EDITOR, &mut transfers, &mut host);
    deleted(true);
    step_changes(&ids, false, EDITOR, &mut transfers, &mut host);
    deleted(false);
    assert_eq!(be_host_base::notices::shown().len(), 0);
}
