use super::*;

/// A folder a newer build wrote into takes no block in, so the block stays where it was, and the
/// person is told why.
#[test]
fn a_block_moved_into_a_folder_a_newer_build_wrote_stays_where_it_was() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let files = folder("Files");
    let note = note_in(files, &mut transfers, &mut host);
    let newer = newer_folder("Newer folder", Uuid::from_u128(1));

    let source = SidebarDragSource::Block(files);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, newer, false);
    step_until(&mut transfers, &mut host, "answered it", str::is_empty);
    assert!(refused(
        "Note wasn't moved: a newer version of be-host changed Newer folder. Update this device, then try again."
    ));
    be_host_stack::flush();
    wait_lists(files, &[note]);
    assert_eq!(parent_now(note), Some(BlockParent::Block(files)));
}
