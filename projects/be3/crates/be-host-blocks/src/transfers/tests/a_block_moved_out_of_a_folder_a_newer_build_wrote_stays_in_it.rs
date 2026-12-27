use super::*;

/// A folder a newer build wrote into lets no block go: the destination, which has it by then,
/// gives it up again, and the person is told why.
#[test]
fn a_block_moved_out_of_a_folder_a_newer_build_wrote_stays_in_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let files = folder("Files");
    let note = block_of(NOTE, "Note", BlockParent::Root);
    let newer = newer_folder("Newer folder", note);
    be_host_stack::set_parent(note, BlockParent::Block(newer));

    let source = SidebarDragSource::Block(newer);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, files, false);
    step_until(&mut transfers, &mut host, "asked the source", |stages| {
        stages.contains("taking out")
    });
    wait_lists(files, &[note]);
    step_until(&mut transfers, &mut host, "put it back", str::is_empty);
    assert!(refused(
        "Note wasn't moved: a newer version of be-host changed Newer folder. Update this device, then try again."
    ));
    wait_lists(files, &[]);
    wait_lists(newer, &[note]);
    assert_eq!(parent_now(note), Some(BlockParent::Block(newer)));
}
