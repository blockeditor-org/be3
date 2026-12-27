use super::*;

/// A read of a log that began before another one stopped at a newer build's record may show the
/// log from before it, so its answer does not end what that one found: the log is read again
/// before a key is judged by it, until a read begun after answers.
#[test]
fn a_log_found_behind_while_it_is_read_is_read_again() {
    let creator = RecoveryPhrase::generate().secret();
    let (creator_id, block) = (Uuid::new_v4(), Uuid::new_v4());
    let root = Entry::root(&creator, creator_id.into_bytes(), log_of(block));
    let log: Vec<Step> = vec![root.clone().into()];
    let checked = be_block_keys::check_log(log_of(block), root.hash(), &log, &|_| None).unwrap();
    let book = crate::KeyBook::new(creator_id, Uuid::new_v4(), creator, Keyring::new());
    book.pin_root(block, root.hash());
    book.note_log(block, &checked, &log, book.marks());
    let (scope, _) = book.mint_scope(block, None).unwrap();
    assert!(book.logs_to_read(scope, block).is_empty());

    let slow = book.marks();
    book.stopped(block);
    book.note_log(block, &checked, &log, slow);
    assert_eq!(book.logs_to_read(scope, block), vec![block]);

    book.note_log(block, &checked, &log, book.marks());
    assert!(book.logs_to_read(scope, block).is_empty());
}
