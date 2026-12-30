use super::*;

/// The app is told that all it made is held (`Command::Keep`) only once an import is: a kill amid
/// a large one would lose the rest of it.
#[test]
fn an_import_counts_as_made_until_all_of_it_is_kept() {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let mut uploads = Uploads::new(&shared);
    let blocks = vec![(saved(Uuid::new_v4(), None), BlockParent::Root)];
    let id = blocks[0].0.id;
    uploads.adding().add(blocks.clone(), None);
    assert!(uploads.makes());

    uploads.queue.borrow_mut().kept(&blocks);
    assert!(!uploads.makes(), "it is yet to be sent");
    assert!(uploads.defer(edit(id)).is_none());
    assert!(uploads.makes(), "what is typed in it waits for that");
}
