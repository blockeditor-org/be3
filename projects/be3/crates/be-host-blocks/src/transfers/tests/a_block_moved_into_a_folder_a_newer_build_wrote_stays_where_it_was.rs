use super::*;

/// A document whose root holds nothing but field 100, which holds nothing and must be understood.
const NEWER: [u8; 5] = [0x18, 3, 0x00, 0x91, 0x03];

/// A folder a newer build wrote into takes no block in, so the block stays where it was, and the
/// person is told why.
#[test]
fn a_block_moved_into_a_folder_a_newer_build_wrote_stays_where_it_was() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let files = folder("Files");
    let note = note_in(files, &mut transfers, &mut host);
    let newer = Uuid::new_v4();
    MADE.with_borrow_mut(|made| made.push(be_host_stack::Query::Block(newer)));
    ask();
    be_host_stack::create(
        newer,
        FolderContent::CONTENT_TYPE,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Newer folder"),
        Some(be_lib_parts::WrittenContent::whole(NEWER.to_vec())),
        false,
    );
    be_host_stack::wait_until("the block is listed, editable", |_| {
        be_host_stack::access(newer).can_edit().then_some(())
    });

    transfers.queue_move(
        &mut host,
        Change::own(),
        note,
        NOTE,
        SidebarDragSource::Block(files),
        newer,
        false,
    );
    step_until(
        &mut transfers,
        &mut host,
        "answered the move",
        str::is_empty,
    );
    assert!(refused("A newer version of be-host changed Newer folder"));
    be_host_stack::flush();
    wait_lists(files, &[note]);
    assert_eq!(parent_now(note), Some(BlockParent::Block(files)));
}
