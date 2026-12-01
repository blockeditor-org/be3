use super::*;
use be_block_graph::Access;

/// Revoking a manager of a folder commits to the logs below where they granted on its
/// authority, at their heads (`be_block_keys::Below`; guides/blocks/keys.md, "Commitments
/// below"), which the server checks. A revocation whose commitments a log below moved past
/// before it was written (the revoked manager granted there meanwhile) is refused as
/// `BelowMoved`, and signed again with what the server says now, so it lands; what the manager
/// granted before still checks for a reader below.
#[tokio::test]
async fn a_revocation_above_commits_to_the_logs_below_and_is_signed_again_when_one_moves() {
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

    // The admin signs Bob's revocation and asks what it commits to, as a write does.
    let mut revocation = vec![
        admin
            .grant_op(team, bob.account(), Access::None, None)
            .await
            .unwrap(),
    ];
    admin.commit_below(&mut revocation).await.unwrap();
    let committed = |op: &be_block_protocol::Op| {
        be_block_keys::Entry::decode(op.log_records()[0])
            .unwrap()
            .below
    };
    let note_head = || async {
        admin
            .access_log(note)
            .await
            .unwrap()
            .last()
            .unwrap()
            .hash()
    };
    assert_eq!(
        committed(&revocation[0]),
        vec![be_block_keys::Below {
            block: note.into_bytes(),
            head: note_head().await,
        }],
        "the revocation commits to the note's log, where Bob granted on the folder's authority"
    );

    // Meanwhile Bob grants Dave the note: its log moves past what the revocation commits to.
    let dave_identity = bob.verified_identity(dave.account()).unwrap();
    bob.share(note, dave.account(), Access::View, &dave_identity)
        .await
        .unwrap();
    assert!(
        admin.resend(revocation).await,
        "the revocation is signed again with what the server says now, and lands"
    );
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
    assert_eq!(
        revoked.below,
        vec![be_block_keys::Below {
            block: note.into_bytes(),
            head: note_head().await,
        }]
    );

    // Bob's grants, both made before the revocation, still check for a device of the admin's
    // that reads the note's log from its root, against the folder's log with the revocation.
    let laptop = harness
        .device(&admin, &refs::RefsDb::memory(), &MemoryStore::new())
        .await;
    laptop.refresh_keys(None).await.unwrap();
    let read = laptop
        .access_log(note)
        .await
        .expect("the note's log checks past the revocation, which commits to all of it");
    assert_eq!(read.last().map(be_block_keys::Entry::hash), Some(note_head().await));
    harness.stop().await;
}
