use super::*;

/// A note brought into a presentation and moved on to another: two undos in the first, one right
/// after the other, take both back, the second once the first put the note back in it. So do two
/// redos.
#[test]
fn a_second_undo_waits_for_the_move_before_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [first, second] = ["First", "Second"].map(presentation);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(first, &mut transfers, &mut host);
    let source = SidebarDragSource::Block(first);
    transfers.queue_move(&mut host, note, NOTE, source, second, false);
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);

    let commands = [
        (be_sdk_api::BlockCommand::Undo, BlockParent::Root, false),
        (
            be_sdk_api::BlockCommand::Redo,
            BlockParent::Block(second),
            true,
        ),
    ];
    for (command, parent, there) in commands {
        for _ in 0..2 {
            transfers.queue(&mut host, first, command.clone());
        }
        step_until(&mut transfers, &mut host, "stepped twice", str::is_empty);
        be_host_stack::flush();
        assert_eq!(parent_now(note), Some(parent));
        wait_listed(second, note, there);
        wait_lists(first, &[]);
    }
}
