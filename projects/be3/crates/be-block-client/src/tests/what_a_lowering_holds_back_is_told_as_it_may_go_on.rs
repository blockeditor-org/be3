use super::*;

/// While a log falls short of a lowering this device sends or appended to it, what would seal
/// under it is refused as if for a missing key, and no key arriving ends that. So each way it
/// ends is told as keys arriving are (`KeyBook::on_opened`), for what was refused to go again:
/// the write answered or lost, a read answering for a lost one, and a log that holds it checked.
#[test]
fn what_a_lowering_holds_back_is_told_as_it_may_go_on() {
    let creator = RecoveryPhrase::generate().secret();
    let reader = RecoveryPhrase::generate().secret();
    let (creator_id, reader_id) = (Uuid::new_v4(), Uuid::new_v4());
    let block = Uuid::new_v4();
    let root = Entry::root(&creator, creator_id.into_bytes(), log_of(block));
    let check = |steps: &[Step]| {
        be_block_keys::check_log(log_of(block), root.hash(), steps, &|_| None).unwrap()
    };
    let grant = |steps: &[Step], level: Level| -> Entry {
        check(steps)
            .next(
                &creator,
                creator_id.into_bytes(),
                log_of(block),
                Record::Grant(Grant {
                    grantee: reader_id.into_bytes(),
                    identity: reader.identity(),
                    level,
                    authority: Authority::Log,
                }),
            )
            .unwrap()
    };
    let mut log: Vec<Step> = vec![root.clone().into()];
    log.push(grant(&log, Level::View).into());
    let revoked = grant(&log, Level::None);
    let mut after = log.clone();
    after.push(revoked.clone().into());

    let book = crate::KeyBook::new(creator_id, Uuid::new_v4(), creator.clone(), Keyring::new());
    book.pin_root(block, root.hash());
    book.note_log(block, &check(&log), &log, book.marks());
    let told = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    book.on_opened({
        let told = std::sync::Arc::clone(&told);
        move || {
            told.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    });
    let told = || told.swap(0, std::sync::atomic::Ordering::SeqCst);

    // Two writes at once, the first lost: nothing goes on until neither is in flight.
    let lost = book.sending(&revoked.encode()).expect("it lowers");
    let other = book.sending(&revoked.encode()).expect("it lowers");
    book.sent(lost, false);
    assert_eq!(told(), 0, "told with a lowering still in flight");
    book.sent(other, false);
    assert_eq!(told(), 1, "the lost writes' end was not told");

    // A read answers for them.
    let unsure = book.is_unsure(block).expect("neither was answered");
    assert!(book.answered(block, unsure));
    assert!(!book.awaiting(block));
    assert_eq!(told(), 1, "the read that answered was not told");

    // One the server took is awaited until a log that holds it is checked.
    let taken = book.sending(&revoked.encode()).expect("it lowers");
    assert_eq!(book.appended(&revoked.encode()), Some(block));
    assert!(book.sent(taken, true));
    assert_eq!(told(), 1, "the write's answer was not told");
    assert!(book.awaiting(block));
    book.note_log(block, &check(&after), &after, book.marks());
    assert!(!book.awaiting(block));
    assert_eq!(told(), 1, "the log that holds the lowering was not told");
    book.note_log(block, &check(&after), &after, book.marks());
    assert_eq!(told(), 0, "told again with nothing held back");
}
