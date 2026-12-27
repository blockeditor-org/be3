use super::*;

/// A file put after another, which is then deleted: an undo asked for while the delete is still
/// under way takes that back once it is done, and the next, right after it, the place.
#[test]
fn changes_wait_for_those_before_them() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let _folders = folders_reorder();
    let files = folder("Files");
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let [first, second, third] = [(); 3].map(|()| note_in(files, &mut transfers, &mut host));
    let ids = [1, 2].map(Uuid::from_u128);
    let place = reordering(ids[0], files, None, Some(second));
    transfers.queue(&mut host, EDITOR, first, place);
    step_until(&mut transfers, &mut host, "reordered it", str::is_empty);
    wait_lists(files, &[second, first, third]);
    let delete = deleting(ids[1], NOTE, BlockParent::Block(files));
    transfers.queue(&mut host, EDITOR, second, delete);

    for id in [ids[1], ids[0]] {
        let stepped = step_changes(&[id], true, EDITOR, &mut transfers, &mut host);
        assert_eq!(stepped, Stepped::Made);
    }
    wait_lists(files, &[first, second, third]);
    assert_eq!(be_host_base::notices::shown().len(), 0);
}
