use super::*;

use be_block_graph::Access;

/// A new recovery phrase retires the old keys in every log that names some for the account, so
/// what someone else puts in their own block's log never keeps it from taking one: the offer of a
/// block it reads through the one above follows it to its new keys, and an offer withdrawn, one
/// that a ban ended, and a ban where it never was ask nothing of it.
#[tokio::test]
async fn a_new_phrase_is_taken_by_an_account_offered_a_block_or_banned_from_one() {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let alice = harness.member(&admin, "alice@example.com").await;
    let bob = harness.member(&admin, "bob@example.com").await;
    befriend(&alice, &bob).await;
    let plans = workspace(&alice, "Plans").await;
    let bobs = alice.verified_identity(bob.account()).unwrap();
    alice
        .share(plans, bob.account(), Access::Edit, &bobs)
        .await
        .unwrap();
    let mut notes = Vec::new();
    for _ in 0..3 {
        let note = alice
            .create::<TextContent>(BlockParent::Block(plans))
            .await
            .unwrap();
        alice.transfer(note, bob.account()).await.unwrap();
        notes.push(note);
    }
    let [offered, withdrawn, ended] = notes[..] else {
        unreachable!()
    };
    alice.transfer(withdrawn, alice.account()).await.unwrap();
    alice.ban(ended, bob.account()).await.unwrap();
    let closed = workspace(&alice, "Closed").await;
    alice.ban(closed, bob.account()).await.unwrap();

    let fresh = new_phrase(
        &bob.connection(),
        bob.account(),
        &bob.keys().identity().clone(),
    )
    .await;

    let standing = |block| {
        let alice = &alice;
        async move { alice.checked_access(block).await.unwrap().1.offered }
    };
    assert_eq!(
        standing(offered).await,
        Some((bob.account().into_bytes(), fresh.identity())),
        "the offer names the keys the account has now"
    );
    for block in [withdrawn, ended, closed] {
        assert_eq!(standing(block).await, None);
    }

    harness.stop().await;
}
