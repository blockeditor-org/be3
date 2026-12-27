use super::*;

/// A copy put in a folder is taken back by deleting it there, and made again: once it was moved
/// to another folder it stays, and the person is told why. So does a workspace, which is at the
/// root.
#[test]
fn a_copy_moved_on_is_not_deleted_by_an_undo() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [files, other] = ["Files", "Other"].map(folder);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let ids = [1, 2, 3].map(Uuid::from_u128);
    let copy = block_of(NOTE, "Copy", BlockParent::Block(files));
    let top = folder("Top");
    let into = BlockParent::Block(files);
    transfers.queue(&mut host, EDITOR, copy, placing(ids[0], NOTE, into, false));
    let made = placing(
        ids[1],
        FolderContent::CONTENT_TYPE,
        BlockParent::Root,
        false,
    );
    transfers.queue(&mut host, EDITOR, top, made);
    step_until(&mut transfers, &mut host, "placed it", str::is_empty);
    wait_lists(files, &[copy]);
    for (undone, listed, at) in [
        (true, &[][..], BlockParent::Detached),
        (false, &[copy], BlockParent::Root),
    ] {
        let stepped = step_changes(&ids[..2], undone, EDITOR, &mut transfers, &mut host);
        assert_eq!(stepped, Stepped::Made);
        wait_lists(files, listed);
        assert_eq!(parent_now(top), Some(at));
    }
    // The one already there, as a picker puts what it makes, is no other.
    transfers.queue(&mut host, EDITOR, copy, placing(ids[2], NOTE, into, false));
    assert!(transfers.is_empty());

    transfers.queue(
        &mut host,
        None,
        copy,
        moving(Uuid::from_u128(4), files, other),
    );
    step_until(&mut transfers, &mut host, "moved it on", str::is_empty);
    for id in [ids[0], ids[2]] {
        let stepped = step_changes(&[id], true, EDITOR, &mut transfers, &mut host);
        assert_eq!(stepped, Stepped::Never);
    }
    assert!(refused(
        "Copy has been moved since, so that can't be undone."
    ));
    be_host_stack::flush();
    wait_lists(other, &[copy]);
    assert_eq!(parent_now(copy), Some(BlockParent::Block(other)));
}
