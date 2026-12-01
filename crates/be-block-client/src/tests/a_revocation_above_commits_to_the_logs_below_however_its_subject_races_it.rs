use super::*;
use be_block_graph::Access;

/// Revoking a manager of a folder commits to the logs below where they granted on its
/// authority, at their heads (`be_block_keys::Below`; guides/blocks/keys.md, "Commitments
/// below"), which the server checks. Asking what to commit to reserves the revocation: the
/// manager being revoked, racing to grant below on the folder's authority meanwhile, is
/// refused, though they ask about a revocation of their own grant themselves, so the logs
/// below hold still and the revocation lands at its first write, however the manager races
/// it. What they granted before still checks for a reader below.
#[tokio::test]
async fn a_revocation_above_commits_to_the_logs_below_however_its_subject_races_it() {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let bob = harness.member(&admin, "bob@example.com").await;
    let carol = harness.member(&admin, "carol@example.com").await;
    let dave = harness.member(&admin, "dave@example.com").await;
    befriend(&bob, &carol).await;
    befriend(&bob, &dave).await;
    let team = workspace(&admin, "Team").await;
    let bob_identity = admin.verified_identity(bob.account()).unwrap();
    admin
        .share(team, bob.account(), Access::Manage, &bob_identity)
        .await
        .unwrap();
    let note = admin
        .create::<be_type_text::TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    bob.refresh_keys(None).await.unwrap();
    let carol_identity = bob.verified_identity(carol.account()).unwrap();
    bob.share(note, carol.account(), Access::View, &carol_identity)
        .await
        .unwrap();
    let note_head = || async {
        admin
            .access_log(note)
            .await
            .unwrap()
            .last()
            .unwrap()
            .hash()
    };
    let committed = vec![be_block_keys::Below {
        block: note.into_bytes(),
        head: note_head().await,
    }];

    // The admin signs Bob's revocation and asks what it commits to, as a write does.
    let mut revocation = vec![
        admin
            .grant_op(team, bob.account(), Access::None, None)
            .await
            .unwrap(),
    ];
    admin.commit_below(&mut revocation).await.unwrap();
    assert_eq!(
        be_block_keys::Entry::decode(revocation[0].log_records()[0])
            .unwrap()
            .below,
        committed,
        "the revocation commits to the note's log, where Bob granted on the folder's authority"
    );

    // Bob asks what a revocation of his own grant would commit to, which reserves it too, and
    // never writes it: asking holds off his records below as the admin's asking does, whoever
    // asks, so it frees him of nothing.
    let mut own = vec![
        bob.grant_op(team, bob.account(), Access::None, None)
            .await
            .unwrap(),
    ];
    bob.commit_below(&mut own).await.unwrap();

    // Bob races to grant Dave the note on the folder's authority: refused while the revocation
    // is reserved, so the note's log holds still.
    let dave_identity = bob.verified_identity(dave.account()).unwrap();
    assert!(
        bob.share(note, dave.account(), Access::View, &dave_identity)
            .await
            .is_err(),
        "a record below by the account being revoked waits on the revocation"
    );
    assert_eq!(note_head().await, committed[0].head);
    admin
        .write_appending(revocation)
        .await
        .expect("the revocation lands at its first write");
    let revoked = admin.access_log(team).await.unwrap().pop().unwrap();
    assert!(
        matches!(
            &revoked.record,
            be_block_keys::Record::Grant(grant)
                if grant.grantee == bob.account().into_bytes()
                    && grant.level == be_block_keys::Level::None
        ),
        "the folder's log ends in Bob's revocation"
    );
    assert_eq!(revoked.below, committed);
    assert!(
        bob.share(note, dave.account(), Access::View, &dave_identity)
            .await
            .is_err(),
        "and once revoked, Bob grants nothing below"
    );

    // Bob's grant, made before the revocation, still checks for a device of the admin's that
    // reads the note's log from its root, against the folder's log with the revocation.
    let laptop = harness
        .device(&admin, &refs::RefsDb::memory(), &MemoryStore::new())
        .await;
    laptop.refresh_keys(None).await.unwrap();
    let read = laptop
        .access_log(note)
        .await
        .expect("the note's log checks past the revocation, which commits to all of it");
    assert_eq!(
        read.last().map(be_block_keys::Entry::hash),
        Some(committed[0].head)
    );
    harness.stop().await;
}
