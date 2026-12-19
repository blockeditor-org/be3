use super::*;

/// A lowering this device appended that a proof path shows only as a reduced entry past its
/// last whole entry is still awaited: the kept head stops at the last whole entry, so a whole
/// log served later without the lowering must still be withheld, and the log is still behind
/// it, so every epoch it judges stays outdated.
#[test]
fn an_awaited_lowering_shown_past_a_paths_last_whole_entry_is_still_awaited() {
    let creator = RecoveryPhrase::generate().secret();
    let reader = RecoveryPhrase::generate().secret();
    let (creator_id, reader_id, other_id) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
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
    let grant = |steps: &[Step], grantee: Uuid, level| -> Step {
        check(steps)
            .next(
                &creator,
                creator_id.into_bytes(),
                block.into_bytes(),
                Record::Grant(Grant {
                    grantee: grantee.into_bytes(),
                    identity: reader.identity(),
                    level,
                    authority: Authority::Log,
                }),
            )
            .unwrap()
            .into()
    };
    let mut whole: Vec<Step> = vec![root.clone().into()];
    whole.push(grant(&whole, other_id, Level::Edit));
    whole.push(grant(&whole, reader_id, Level::View));
    whole.push(grant(&whole, other_id, Level::None));
    let lowering = whole[3].hash();
    let path: Vec<Step> = match &whole[3] {
        Step::Entry(entry) => whole[..3]
            .iter()
            .cloned()
            .chain([Step::Reduced(entry.reduced())])
            .collect(),
        Step::Reduced(_) => unreachable!(),
    };
    let book = crate::KeyBook::new(reader_id, Uuid::new_v4(), reader, Keyring::new());
    book.set_awaited([(block, std::collections::BTreeSet::from([lowering]))]);
    book.note_log(block, &check(&path), &path);
    assert!(
        book.awaiting(block),
        "a log holding the lowering only past its last whole entry is not behind it"
    );
    let without = &whole[..3];
    assert!(
        matches!(
            book.served(block, &check(without)),
            crate::keys::Served::Withheld
        ),
        "a whole log without the lowering is taken once a path showed it past its last whole entry"
    );
    assert_eq!(
        book.awaited(block),
        std::collections::BTreeSet::from([lowering])
    );
}
