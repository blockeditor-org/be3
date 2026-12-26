use super::*;

/// A note dropped among another folder's: one undo in either folder puts it back between the
/// notes it lay between, its parent with it, and one redo there moves it again.
#[test]
fn one_undo_in_either_folder_takes_a_whole_move_back() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (from, to) = (folder("From"), folder("To"));
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let [before, note, after] = [(); 3].map(|()| note_in(from, &mut transfers, &mut host));
    let [first, last] = [(); 2].map(|()| note_in(to, &mut transfers, &mut host));

    let source = SidebarDragSource::Block(from);
    transfers.queue_move(&mut host, note, NOTE, source, to, false);
    transfers.queue_reorder(&mut host, note, to, Some(first));
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    for folder in [to, from] {
        wait_lists(to, &[first, note, last]);
        wait_lists(from, &[before, after]);
        assert_eq!(parent_now(note), Some(BlockParent::Block(to)));

        step_back(folder, false, &mut transfers, &mut host);
        wait_lists(to, &[first, last]);
        wait_lists(from, &[before, note, after]);
        assert_eq!(parent_now(note), Some(BlockParent::Block(from)));

        step_back(folder, true, &mut transfers, &mut host);
    }

    step_back(to, false, &mut transfers, &mut host);
    // The steps before the move come next: that which brought the last note from the root.
    step_back(to, false, &mut transfers, &mut host);
    wait_lists(to, &[first]);
    assert_eq!(parent_now(last), Some(BlockParent::Root));
}
