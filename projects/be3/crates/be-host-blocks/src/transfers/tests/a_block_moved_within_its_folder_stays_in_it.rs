use super::*;

#[test]
fn a_block_moved_within_its_folder_stays_in_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let files = folder("Files");
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(files, &mut transfers, &mut host);

    let source = SidebarDragSource::Block(files);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, files, false);
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    be_host_stack::flush();
    wait_listed(files, note, true);
}
