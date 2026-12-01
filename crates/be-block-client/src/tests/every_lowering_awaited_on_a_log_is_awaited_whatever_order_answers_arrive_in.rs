use super::*;

/// Every lowering this device appended to a log is awaited until a log checked here holds it,
/// whatever order their answers arrive in (`KeyBook::appended`): one answered late, or found
/// landed by a read of another log, joins what is awaited rather than replacing it, so the
/// server cannot withhold either from a log that holds only the other.
#[test]
fn every_lowering_awaited_on_a_log_is_awaited_whatever_order_answers_arrive_in() {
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
    for answers in [[&x, &a], [&a, &x]] {
        let book = crate::KeyBook::new(creator_id, Uuid::new_v4(), creator.clone(), Keyring::new());
        book.pin_root(block, root.hash());
        book.note_log(block, &check(&log), &log);
        for answered in answers {
            assert_eq!(book.appended(&answered.encode()), Some(block));
        }
        assert_eq!(book.awaited(block), both, "a lowering awaited was replaced");
        assert!(
            matches!(
                book.served(block, &check(&after_x)),
                crate::keys::Served::Withheld
            ),
            "a log holding only the older lowering was taken"
        );
        book.note_log(block, &check(&after_a), &after_a);
        assert!(
            book.awaited(block).is_empty(),
            "a log holding both still awaits"
        );
    }
}
