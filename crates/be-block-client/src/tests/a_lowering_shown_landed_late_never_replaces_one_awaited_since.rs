use super::*;

/// A lowering whose answer was lost, found landed by a read of another log it carried records
/// to (`KeyBook::landed`), is awaited on its log only where nothing is awaited yet: a lowering
/// awaited there already was answered after it was sent, so it is the newer, and putting the
/// older one in its place would let the server withhold the newer one from a log that holds
/// only the older.
#[test]
fn a_lowering_shown_landed_late_never_replaces_one_awaited_since() {
    let creator = RecoveryPhrase::generate().secret();
    let (ada, bo) = (
        RecoveryPhrase::generate().secret(),
        RecoveryPhrase::generate().secret(),
    );
    let creator_id = Uuid::new_v4();
    let block = Uuid::new_v4();
    let root = Entry::root(
        &creator,
        creator_id.into_bytes(),
        LogKind::Block,
        block.into_bytes(),
    );
    let check = |steps: &[Step]| {
        be_block_keys::check_log(
            LogKind::Block,
            block.into_bytes(),
            root.hash(),
            steps,
            &|_| None,
        )
        .unwrap()
    };
    let grant = |steps: &[Step], reader: &be_block_keys::RecoverySecret, id: Uuid, level: Level| -> Entry {
        check(steps)
            .next(
                &creator,
                creator_id.into_bytes(),
                block.into_bytes(),
                Record::Grant(Grant {
                    grantee: id.into_bytes(),
                    identity: reader.identity(),
                    level,
                    authority: Authority::Log,
                }),
            )
            .unwrap()
    };
    let (ada_id, bo_id) = (Uuid::new_v4(), Uuid::new_v4());
    let mut log: Vec<Step> = vec![root.clone().into()];
    log.push(grant(&log, &ada, ada_id, Level::View).into());
    log.push(grant(&log, &bo, bo_id, Level::View).into());
    let book = crate::KeyBook::new(creator_id, Uuid::new_v4(), creator.clone(), Keyring::new());
    book.pin_root(block, root.hash());
    book.note_log(block, &check(&log), &log);

    // A, sent first, lost its answer; B, built on the log after A, was answered.
    let a = grant(&log, &ada, ada_id, Level::None);
    let mut after_a = log.clone();
    after_a.push(a.clone().into());
    let b = grant(&after_a, &bo, bo_id, Level::None);
    assert_eq!(book.appended(&b.encode()), Some(block));
    assert_eq!(book.awaited(block), Some(b.hash()));
    assert_eq!(book.landed(&a.encode()), Some(block));
    assert_eq!(
        book.awaited(block),
        Some(b.hash()),
        "a lowering found landed late replaced the newer one awaited"
    );

    // With nothing awaited, the one found landed is.
    let other = crate::KeyBook::new(creator_id, Uuid::new_v4(), creator.clone(), Keyring::new());
    other.pin_root(block, root.hash());
    other.note_log(block, &check(&log), &log);
    assert_eq!(other.landed(&a.encode()), Some(block));
    assert_eq!(other.awaited(block), Some(a.hash()));
}
