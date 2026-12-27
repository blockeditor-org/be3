use super::*;

/// A note moved out of a presentation: one undo there puts its slide back where it was and the
/// note in it, out of the folder it went to, which keeps no steps of its own, and one redo moves
/// it again. Moved between two presentations, an undo in either does.
#[test]
fn one_undo_takes_a_whole_move_back() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (from, folder, other) = (presentation("From"), folder("To"), presentation("Other"));
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let [before, note, after] = [(); 3].map(|()| note_in(from, &mut transfers, &mut host));

    for (to, undone_in) in [(folder, from), (other, other), (other, from)] {
        let source = SidebarDragSource::Block(from);
        transfers.queue_move(&mut host, Change::own(), note, NOTE, source, to, false);
        step_until(&mut transfers, &mut host, "moved it", str::is_empty);
        for redo in [true, false] {
            wait_lists(to, &[note]);
            wait_lists(from, &[before, after]);
            assert_eq!(parent_now(note), Some(BlockParent::Block(to)));

            step_back(undone_in, false, &mut transfers, &mut host);
            wait_lists(to, &[]);
            wait_lists(from, &[before, note, after]);
            assert_eq!(parent_now(note), Some(BlockParent::Block(from)));
            if redo {
                step_back(undone_in, true, &mut transfers, &mut host);
            }
        }
    }

    // The step before the moves comes next: that which brought the last note from the root.
    step_back(from, false, &mut transfers, &mut host);
    wait_lists(from, &[before, note]);
    assert_eq!(parent_now(after), Some(BlockParent::Root));
}
