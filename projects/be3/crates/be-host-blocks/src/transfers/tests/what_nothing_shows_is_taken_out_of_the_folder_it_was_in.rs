use super::*;

/// What a host asks of the stack for the transfers under way, as `StackEditors` does.
fn asked(transfers: &Transfers) -> Vec<be_host_stack::Query> {
    (transfers.blocks().map(be_host_stack::Query::Block))
        .chain(transfers.reads())
        .collect()
}

/// Lets go of every block, as when nothing shows them, then has `queue` ask for a move of one of
/// them and sees it through.
fn see_through(
    blocks: &[Uuid],
    shown: Uuid,
    transfers: &mut Transfers,
    host: &mut Typed,
    queue: impl FnOnce(&mut Transfers, &mut Typed),
) {
    let ask = |mut asked: Vec<_>| {
        asked.push(be_host_stack::Query::Block(shown));
        be_host_stack::want(be_host_stack::Owner::Host, asked);
        be_host_stack::flush_and_send();
    };
    ask(Vec::new());
    be_host_stack::wait_until("the stack let go of what nothing shows", |_| {
        let gone = |block: &Uuid| be_host_stack::node(*block).is_none();
        blocks.iter().all(gone).then_some(())
    });
    host.0.clear();
    queue(transfers, host);
    assert_eq!(be_host_base::notices::shown(), [], "nothing is refused");
    while !transfers.is_empty() {
        let wanted = asked(transfers);
        ask(wanted.clone());
        be_host_stack::wait_until("the transfer goes on", |_| {
            let known = |transfer: &PendingTransfer| {
                !transfer.unchecked
                    || (be_host_stack::node(transfer.child).is_some()
                        && transfer.takes_from().is_none_or(read))
            };
            let on = answered(transfers) && transfers.transfers.iter().all(known);
            (on || asked(transfers) != wanted).then_some(())
        });
        transfers.step(host);
    }
    super::ask();
}

/// A block cut in a folder that was closed since is pasted elsewhere once the paste is answered,
/// when the stack may have let go of both: it leaves the folder, which would else keep a link to
/// it. So does a link.
#[test]
fn what_nothing_shows_is_taken_out_of_the_folder_it_was_in() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    // Not held, as `folder` holds one.
    let from = block_of(FolderContent::CONTENT_TYPE, "From", BlockParent::Root);
    let to = folder("To");
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(from, &mut transfers, &mut host);
    let linked = block_of(NOTE, "Linked", BlockParent::Root);
    transfers.queue_placement(&mut host, Change::own(), linked, NOTE, from, true);
    step_until(&mut transfers, &mut host, "linked it", str::is_empty);
    wait_listed(from, linked, true);

    see_through(
        &[note, from],
        to,
        &mut transfers,
        &mut host,
        |transfers, host| {
            transfers.queue_placement(host, Change::own(), note, NOTE, to, false);
        },
    );
    wait_listed(to, note, true);
    wait_listed(from, note, false);
    assert_eq!(parent_now(note), Some(BlockParent::Block(to)));

    // A link moves whatever the account may do with the block itself.
    be_host_stack::simulate_access(linked, Some(Access::View));
    see_through(
        &[linked, from],
        to,
        &mut transfers,
        &mut host,
        |transfers, host| {
            let source = SidebarDragSource::Block(from);
            transfers.queue_move(host, Change::own(), linked, NOTE, source, to, true);
        },
    );
    wait_listed(to, linked, true);
    wait_listed(from, linked, false);
    assert_eq!(parent_now(linked), Some(BlockParent::Root));
    assert_eq!(be_host_base::notices::shown(), [], "nothing is refused");
    be_host_stack::forget_simulated_access();
}
