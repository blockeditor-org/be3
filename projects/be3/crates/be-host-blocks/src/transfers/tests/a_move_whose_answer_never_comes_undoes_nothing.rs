use super::*;

/// The source may have let the block go before the stack stopped: taken out of its destination
/// too, it would be in neither.
#[test]
fn a_move_whose_answer_never_comes_undoes_nothing() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (from, to) = (folder("From"), folder("To"));
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(from, &mut transfers, &mut host);
    let source = SidebarDragSource::Block(from);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, to, false);
    step_until(&mut transfers, &mut host, "asked the source", |stages| {
        stages.contains("taking out")
    });

    be_host_stack::crash();
    be_host_stack::stop_and_wait();
    transfers.step(&mut host);
    assert_eq!(transfers.stages(), "");
    assert!(!refused("From can't let go of Note"));
}
