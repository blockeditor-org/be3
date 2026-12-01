use super::*;

/// A record below resting on a block above names a head of that block's log, and a server takes
/// it only at the head (`authority_current`), but one colluding with a manager revoked since can
/// append one naming a head from before the revocation. The revocation commits to the logs below
/// where the revoked manager signed on its authority, each at its head then (`Below`), so a
/// record naming a head before it checks only at or before the head it commits to: the
/// manager's honest grant still checks, one placed after the revocation is refused, and a
/// revocation that leaves the log out (a server that answered too little) has even the honest
/// grant refused, failing closed.
#[test]
fn a_record_below_naming_a_head_before_its_signers_revocation_checks_only_where_the_revocation_commits_to_it()
 {
    let alice = RecoveryPhrase::generate().secret();
    let bob = RecoveryPhrase::generate().secret();
    let carol = RecoveryPhrase::generate().secret();
    let dave = RecoveryPhrase::generate().secret();
    let (alice_id, bob_id, carol_id, dave_id) = ([1; 16], [2; 16], [3; 16], [4; 16]);
    let (folder, note) = ([10; 16], [12; 16]);
    let grant = |by: &RecoverySecret,
                 signer,
                 log,
                 previous: &Entry,
                 lowers,
                 grantee,
                 identity,
                 level,
                 authority| {
        Entry::sign(
            by,
            signer,
            log,
            Some(previous.hash()),
            lowers,
            Record::Grant(Grant {
                grantee,
                identity,
                level,
                authority,
            }),
        )
    };

    // Alice's folder, which Bob manages, and her note in it.
    let folder_root = Entry::root(&alice, alice_id, LogKind::Block, folder);
    let bob_manages = grant(
        &alice,
        alice_id,
        folder,
        &folder_root,
        false,
        bob_id,
        bob.identity(),
        Level::Manage,
        Authority::Log,
    );
    let note_root = Entry::root(&alice, alice_id, LogKind::Block, note);
    let note_placed = Entry::sign(
        &alice,
        alice_id,
        note,
        Some(note_root.hash()),
        false,
        Record::Parent(Parent {
            placement: Placement::Block {
                block: folder,
                root: folder_root.hash(),
            },
            authority: Authority::Log,
        }),
    );
    let from_bob = Authority::Inherited(vec![Link {
        block: folder,
        head: bob_manages.hash(),
    }]);
    // Bob, managing the folder, grants Carol the note.
    let to_carol = grant(
        &bob,
        bob_id,
        note,
        &note_placed,
        false,
        carol_id,
        carol.identity(),
        Level::View,
        from_bob.clone(),
    );
    // Alice revokes Bob, committing to the note's log at its head then.
    let bob_revoked = grant(
        &alice,
        alice_id,
        folder,
        &bob_manages,
        true,
        bob_id,
        bob.identity(),
        Level::None,
        Authority::Log,
    );
    let committed = bob_revoked.clone().committing(
        &alice,
        vec![Below {
            block: note,
            head: to_carol.hash(),
        }],
    );
    let check_note = |folder_log: Vec<Entry>, note_log: &[Entry]| {
        let steps: Vec<Step> = folder_log.into_iter().map(Step::from).collect();
        let log = move |_: LogKind, block: [u8; 16]| (block == folder).then(|| steps.clone());
        let logs = Logs::new([0; 16], None, &log);
        let outside = |asked: &Asked| answer(&logs, note, asked);
        check_log(LogKind::Block, note, note_root.hash(), note_log, &outside)
    };
    let honest = [note_root.clone(), note_placed.clone(), to_carol.clone()];
    let folder_log = vec![folder_root.clone(), bob_manages.clone(), committed.clone()];
    let checked = check_note(folder_log.clone(), &honest)
        .expect("a grant made before its signer's revocation, which commits to it, checks");
    assert_eq!(
        checked.grants.get(&carol_id).map(|(level, _)| *level),
        Some(Level::View)
    );

    // Bob, with the server, places a grant to Dave after the revocation, naming the head before
    // it: the revocation commits to the note only up to Carol's grant.
    let to_dave = grant(
        &bob,
        bob_id,
        note,
        &to_carol,
        false,
        dave_id,
        dave.identity(),
        Level::Manage,
        from_bob,
    );
    let forged = [honest.to_vec(), vec![to_dave]].concat();
    assert!(
        check_note(folder_log.clone(), &forged).is_err(),
        "a revoked manager's record placed below after the revocation is refused"
    );
    assert!(
        check_note(
            vec![
                folder_root.clone(),
                bob_manages.clone(),
                bob_revoked.clone()
            ],
            &forged
        )
        .is_err(),
        "and so is it under a revocation that commits to nothing"
    );

    // A revocation that commits to nothing of the note leaves even Carol's grant unchecked: a
    // server that answered the revoker too little fails closed.
    assert!(
        check_note(
            vec![folder_root.clone(), bob_manages.clone(), bob_revoked],
            &honest
        )
        .is_err(),
        "a record below that the revocation does not commit to is refused"
    );
    // One that commits to another block, or to a head the note's log never reached, likewise.
    let elsewhere = bob_revoked_committing(&alice, &committed, [13; 16], to_carol.hash());
    assert!(
        check_note(
            vec![folder_root.clone(), bob_manages.clone(), elsewhere],
            &honest
        )
        .is_err()
    );
    let nowhere = bob_revoked_committing(&alice, &committed, note, [7; 32]);
    assert!(
        check_note(
            vec![folder_root.clone(), bob_manages.clone(), nowhere],
            &honest
        )
        .is_err()
    );

    // A later entry of the note, after the head committed to, leaves Carol's grant checking.
    let later = grant(
        &alice,
        alice_id,
        note,
        &to_carol,
        false,
        dave_id,
        dave.identity(),
        Level::View,
        Authority::Log,
    );
    assert!(check_note(folder_log, &[honest.to_vec(), vec![later]].concat()).is_ok());
}

/// `revocation` signed again by `alice`, committing to `block` at `head` alone.
fn bob_revoked_committing(
    alice: &RecoverySecret,
    revocation: &Entry,
    block: [u8; 16],
    head: EntryHash,
) -> Entry {
    revocation
        .clone()
        .committing(alice, vec![Below { block, head }])
}
