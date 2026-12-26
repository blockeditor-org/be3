use super::*;

/// A log that awaits two lowerings keeps both with the refs: after a reopen of the database a
/// device awaits both, a log holding only one of them is withheld, and one holding both is taken.
#[test]
fn two_awaited_lowerings_are_kept_across_a_restart_and_a_log_holding_one_is_withheld() {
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
    let grant =
        |steps: &[Step], reader: &be_block_keys::RecoverySecret, id: Uuid, level: Level| -> Entry {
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
    // X goes first; A is built on a log holding X. X's answer arrives late, after a read
    // showed X, and A's is lost until a read of another log shows A landed.
    let x = grant(&log, &ada, ada_id, Level::None);
    let mut after_x = log.clone();
    after_x.push(x.clone().into());
    let a = grant(&after_x, &bo, bo_id, Level::None);
    let mut after_a = after_x.clone();
    after_a.push(a.clone().into());
    let both = std::collections::BTreeSet::from([x.hash(), a.hash()]);
    let path = std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4()));
    let scope = refs::Scope {
        server: "server".to_owned(),
        account: creator_id,
        organization: Uuid::new_v4(),
    };
    {
        let kept = refs::RefsDb::open(&path)
            .unwrap()
            .scope(scope.clone())
            .unwrap();
        kept.set_awaited(block, both.clone()).unwrap();
    }
    let reopened = refs::RefsDb::open(&path).unwrap().scope(scope).unwrap();
    assert_eq!(
        reopened.awaited(),
        [(block, both.clone())],
        "the refs lost a lowering of the set"
    );
    let book = crate::KeyBook::new(creator_id, Uuid::new_v4(), creator, Keyring::new());
    book.pin_root(block, root.hash());
    book.set_awaited(reopened.awaited());
    assert_eq!(book.awaited(block), both);
    for (shown, held) in [(&log, "neither"), (&after_x, "only the older")] {
        assert!(
            matches!(
                book.served(block, &check(shown)),
                crate::keys::Served::Withheld
            ),
            "a log holding {held} lowering was taken after a restart"
        );
    }
    assert!(matches!(
        book.served(block, &check(&after_a)),
        crate::keys::Served::Take
    ));
    book.note_log(block, &check(&after_a), &after_a);
    assert!(book.awaited(block).is_empty());
    let _ = std::fs::remove_file(path);
}
