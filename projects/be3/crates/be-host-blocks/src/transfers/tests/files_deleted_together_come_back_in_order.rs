use super::*;

/// Several files deleted from the middle of a folder that nothing has open, in one act and then
/// one by one, come back in their order, by one undo and by as many right after each other.
#[test]
fn files_deleted_together_come_back_in_order() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let _folders = folders_reorder();
    let files = block_of(FolderContent::CONTENT_TYPE, "Files", BlockParent::Root);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let notes = [(); 5].map(|()| note_in(files, &mut transfers, &mut host));
    for at_once in [true, false] {
        let ids = [(); 3].map(|()| Uuid::now_v7());
        for (note, id) in notes[1..].iter().zip(ids) {
            let delete = deleting(id, NOTE, BlockParent::Block(files));
            transfers.queue(&mut host, EDITOR, *note, delete);
            if !at_once {
                step_until(&mut transfers, &mut host, "deleted it", str::is_empty);
            }
        }
        step_until(&mut transfers, &mut host, "deleted them", str::is_empty);
        wait_lists(files, &[notes[0], notes[4]]);
        let undos = match at_once {
            true => vec![&ids[..]],
            false => ids.chunks(1).rev().collect(),
        };
        for undo in undos {
            let stepped = step_changes(undo, true, EDITOR, &mut transfers, &mut host);
            assert_eq!(stepped, Stepped::Made);
        }
        wait_lists(files, &notes);
    }
    assert_eq!(be_host_base::notices::shown().len(), 0);
}
