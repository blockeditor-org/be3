use super::*;

/// Whoever stole a key retired since can sign, with a server, a record below naming a head of the
/// log above from before the retirement, which checks against the honest whole log. The
/// retirement commits to the logs below where the account signed on that log's authority
/// (`Below`), so such a record checks only at or before the head it commits to: the account's
/// grant before it still checks, the thief's after it is refused, though the record's own log
/// never retired the key.
#[test]
fn a_retired_keys_record_below_naming_a_head_before_the_retirement_is_refused() {
    let alice = RecoveryPhrase::generate().secret();
    let bob = RecoveryPhrase::generate().secret();
    let bob_new = RecoveryPhrase::generate().secret();
    let carol = RecoveryPhrase::generate().secret();
    let thief_friend = RecoveryPhrase::generate().secret();
    let (alice_id, bob_id, carol_id, friend_id) = ([1; 16], [2; 16], [3; 16], [5; 16]);
    let (folder, note) = ([10; 16], [12; 16]);
    let grant = |by: &RecoverySecret,
                 signer,
                 log,
                 previous: &Entry,
                 grantee,
                 identity,
                 level,
                 authority| {
        Entry::sign(
            by,
            signer,
            log_of(log),
            Some(previous.hash()),
            false,
            Record::Grant(Grant {
                grantee,
                identity,
                level,
                authority,
            }),
        )
    };

    let folder_root = Entry::root(&alice, alice_id, log_of(folder));
    let bob_manages = grant(
        &alice,
        alice_id,
        folder,
        &folder_root,
        bob_id,
        bob.identity(),
        Level::Manage,
        Authority::Log,
    );
    let note_root = Entry::root(&alice, alice_id, log_of(note));
    let note_placed = Entry::sign(
        &alice,
        alice_id,
        log_of(note),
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
    let to_carol = grant(
        &bob,
        bob_id,
        note,
        &note_placed,
        carol_id,
        carol.identity(),
        Level::View,
        from_bob.clone(),
    );
    // Bob takes a new phrase: his old key is retired in the folder's log, committing to the
    // note's log at Carol's grant. The note's own log is left out of the retirements (as a
    // server could leave it out), so its last word on Bob's key is the old one.
    let retired = Entry::retirement(
        &bob,
        &bob_new,
        bob_id,
        log_of(folder),
        bob_manages.hash(),
        true,
    );
    let committed = retired.clone().committing(
        &bob_new,
        vec![Below {
            block: note,
            head: to_carol.hash(),
        }],
    );
    let check_note = |folder_log: Vec<Entry>, note_log: &[Entry]| {
        let steps: Vec<Step> = folder_log.into_iter().map(Step::from).collect();
        let log = move |_: LogKind, block: [u8; 16]| (block == folder).then(|| steps.clone());
        let logs = Logs::new(ORGANIZATION, None, &log);
        let outside = |asked: &Asked| answer(&logs, note, asked);
        check_log(log_of(note), note_root.hash(), note_log, &outside)
    };
    let honest = [note_root.clone(), note_placed.clone(), to_carol.clone()];
    let folder_log = vec![folder_root.clone(), bob_manages.clone(), committed];
    assert!(
        check_note(folder_log.clone(), &honest).is_ok(),
        "a record its account signed before retiring the key checks"
    );

    // The thief, holding Bob's old key, grants a friend Manage of the note after the
    // retirement, naming the folder's head before it.
    let to_friend = grant(
        &bob,
        bob_id,
        note,
        &to_carol,
        friend_id,
        thief_friend.identity(),
        Level::Manage,
        from_bob,
    );
    assert!(
        check_note(folder_log, &[honest.to_vec(), vec![to_friend]].concat()).is_err(),
        "a retired key's record placed below after the retirement is refused"
    );
    assert!(
        check_note(
            vec![folder_root.clone(), bob_manages.clone(), retired],
            &honest
        )
        .is_err(),
        "a retirement that commits to nothing below leaves the record below refused"
    );
}
