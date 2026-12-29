use super::*;

/// The folder a block is in never says what it lists, as offline: the block goes where it is
/// placed once that was waited for, and the person hears that the folder may still show it.
#[test]
fn a_block_out_of_a_folder_that_cannot_be_read_goes_on_and_says_so() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let from = block_of(FolderContent::CONTENT_TYPE, "From", BlockParent::Root);
    let to = folder("To");
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(from, &mut transfers, &mut host);
    // All but the folder it is in, which the stack lets go of.
    let shown = [note, to].map(be_host_stack::Query::Block).to_vec();
    be_host_stack::want(be_host_stack::Owner::Host, shown);
    be_host_stack::flush_and_send();
    be_host_stack::wait_until("the stack let go of the folder", |_| {
        be_host_stack::node(from).is_none().then_some(())
    });
    transfers.queue_placement(&mut host, Change::own(), note, NOTE, to, false);
    let start = std::time::Duration::from_secs(100);
    transfers.process_transfers_at(&mut host, start);
    assert!(!transfers.is_empty(), "it waits for the folder");
    assert_eq!(be_host_base::notices::shown(), []);
    transfers.process_transfers_at(&mut host, start + UNLISTED_WAIT);
    assert!(refused(
        "The folder it was in couldn't be read, so it may still show Note."
    ));
    step_until(&mut transfers, &mut host, "placed it", str::is_empty);
    wait_listed(to, note, true);
    assert_eq!(parent_now(note), Some(BlockParent::Block(to)));
}
