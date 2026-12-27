use super::*;

/// Two notes moved together, one of which then went on to another folder: neither is taken back,
/// and the person is told why once. Nor is a drop among a folder's files, once one of them is no
/// longer where it was put.
#[test]
fn changes_of_which_one_went_on_are_not_taken_back() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let _folders = folders_reorder();
    let [from, to, on] = ["From", "To", "On"].map(folder);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let notes = [(); 2].map(|()| note_in(from, &mut transfers, &mut host));
    let ids = [1, 2].map(Uuid::from_u128);
    for (note, id) in notes.into_iter().zip(ids) {
        transfers.queue(&mut host, EDITOR, note, moving(id, from, to));
    }
    let gone = moving(Uuid::from_u128(3), to, on);
    transfers.queue(&mut host, None, notes[1], gone);
    step_until(&mut transfers, &mut host, "moved them", str::is_empty);

    step_changes(&ids, true, EDITOR, &mut transfers, &mut host);
    be_host_stack::flush();
    for (container, lists) in [(from, &[][..]), (to, &notes[..1]), (on, &notes[1..])] {
        wait_lists(container, lists);
    }
    assert!(refused(
        "Note has been moved since, so that can't be undone."
    ));
    assert_eq!(be_host_base::notices::shown().len(), 1);

    // Two of the folder's own put first, one of which was moved on since: neither goes back, nor
    // does the one that came with them.
    let more = [(); 3].map(|()| note_in(from, &mut transfers, &mut host));
    let came = note_in(on, &mut transfers, &mut host);
    let ids = [4, 5, 6, 7].map(Uuid::from_u128);
    for (block, command) in [
        (came, moving(ids[0], on, from)),
        (came, reordering(ids[1], from, Some(more[2]), None)),
        (more[1], reordering(ids[2], from, Some(more[0]), Some(came))),
        (
            more[2],
            reordering(ids[3], from, Some(more[0]), Some(more[1])),
        ),
    ] {
        transfers.queue(&mut host, EDITOR, block, command);
    }
    step_until(&mut transfers, &mut host, "dropped them", str::is_empty);
    wait_lists(from, &[came, more[1], more[2], more[0]]);
    let on_since = reordering(Uuid::from_u128(8), from, Some(came), Some(more[0]));
    transfers.queue(&mut host, None, more[1], on_since);
    step_until(&mut transfers, &mut host, "reordered it", str::is_empty);
    let now = [came, more[2], more[0], more[1]];
    wait_lists(from, &now);
    let stepped = step_changes(&ids, true, EDITOR, &mut transfers, &mut host);
    assert_eq!(stepped, Stepped::Never);
    be_host_stack::flush();
    wait_lists(from, &now);
    assert_eq!(parent_now(came), Some(BlockParent::Block(from)));
}
