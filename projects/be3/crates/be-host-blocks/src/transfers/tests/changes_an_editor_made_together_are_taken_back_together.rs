use super::*;

/// Two files dropped before those a folder has, one from another folder and one of its own: one
/// undo puts both back as they were, a redo makes it again, and another editor, or one that
/// closed, takes nothing back.
#[test]
fn changes_an_editor_made_together_are_taken_back_together() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let _folders = folders_reorder();
    let [from, to] = ["From", "To"].map(folder);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let stays = note_in(from, &mut transfers, &mut host);
    let came = note_in(from, &mut transfers, &mut host);
    let last = note_in(from, &mut transfers, &mut host);
    let first = note_in(to, &mut transfers, &mut host);
    let own = note_in(to, &mut transfers, &mut host);

    let ids = [1, 2, 3].map(Uuid::from_u128);
    for (block, command) in [
        (came, moving(ids[0], from, to)),
        (came, reordering(ids[1], to, Some(own), None)),
        (own, reordering(ids[2], to, Some(first), Some(came))),
    ] {
        transfers.queue(&mut host, EDITOR, block, command);
    }
    step_until(&mut transfers, &mut host, "dropped them", str::is_empty);
    wait_lists(to, &[came, own, first]);
    wait_lists(from, &[stays, last]);

    let other = Some(Asker::Editor(7, 4));
    let stepped = step_changes(&ids, true, other, &mut transfers, &mut host);
    assert_eq!(stepped, Stepped::Never);
    assert!(refused("That can't be undone any more."));
    let stepped = step_changes(&ids, true, EDITOR, &mut transfers, &mut host);
    assert_eq!(stepped, Stepped::Made);
    assert_eq!(parent_now(came), Some(BlockParent::Block(from)));
    wait_lists(from, &[stays, came, last]);
    wait_lists(to, &[first, own]);

    let stepped = step_changes(&ids, false, EDITOR, &mut transfers, &mut host);
    assert_eq!(stepped, Stepped::Made);
    wait_lists(to, &[came, own, first]);
    wait_lists(from, &[stays, last]);
    assert_eq!(parent_now(came), Some(BlockParent::Block(to)));

    // One it made is still under way as it closes: that is not remembered either.
    let late = moving(Uuid::from_u128(4), from, to);
    transfers.queue(&mut host, EDITOR, stays, late);
    transfers.asker_closed(Asker::Editor(7, 3));
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    wait_lists(from, &[last]);
    assert_eq!(transfers.made.len(), 0);
    let stepped = step_changes(&ids, true, EDITOR, &mut transfers, &mut host);
    assert_eq!(stepped, Stepped::Never);
}
