use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::{TextBlock, TextContent};

/// Attaching an account, detaching it and attaching it again (`Peer::carry`):
/// its data keys and commits go as they are, under a log and a scope made for the account it goes
/// to, each time with a new epoch to seal under, and what both sides changed meanwhile is merged
/// on the history they share, past a new recovery phrase.
#[tokio::test]
async fn a_local_accounts_block_keeps_its_keys_and_commits_on_a_server_off_it_and_on_it_again() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let team = workspace(&local, "Team").await;
    let note = local
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let commits = saved(&local, note, &["one", "two"]).await;
    let [one, two] = commits[..] else {
        panic!("two were made");
    };
    let keys = |peer: &Peer<MemoryStore>| -> Vec<(Uuid, u64)> {
        (peer.keys().keys_of(note, KeyKind::Data).iter())
            .map(|row| (row.id, row.epoch))
            .collect()
    };
    let made = keys(&local);

    // Attached: made on the server with the same key, the commits the same.
    let laptop = harness.device(&owner, &refs, &store).await;
    laptop
        .carry(
            &local,
            &[],
            &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
        )
        .await
        .unwrap();
    let drained = laptop.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Published {
            block: note,
            head: two
        }),
        "{drained:?}"
    );
    assert_eq!(laptop.pending(), refs::PendingCounts::default());
    let phone = harness.second(&owner).await;
    assert_eq!(text(&phone, note).await, "two");
    assert_eq!(phone.load_reached(two).await.unwrap().parents, [one]);
    let attached = keys(&phone);
    assert_eq!(attached[0], made[0], "the key made offline is gone");
    assert_eq!(attached[1].1, 2, "nothing new is sealed under it");
    assert_eq!(attached.len(), 2);
    let three = phone
        .save(note, &TextBlock::of("three"), Some(two))
        .await
        .unwrap()
        .published()
        .unwrap();

    // Detached, into a local account that holds nothing.
    assert_eq!(text(&laptop, note).await, "three");
    let off = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    off.carry(
        &laptop,
        &[],
        &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
    )
    .await
    .unwrap();
    assert_eq!(off.local_head(note), Some(three));
    assert_eq!(listed(&off, note).await, marked(&[one, two, three], three));
    assert_eq!(text(&off, note).await, "three");

    // Each side has an epoch of its own, and changes the note; the account takes a new phrase.
    phone.rotate(team).await.unwrap();
    assert_eq!(keys(&off)[..2], attached);
    assert_eq!(keys(&phone)[..2], attached);
    assert_eq!((keys(&off)[2].1, keys(&phone)[2].1), (3, 3));
    let theirs = phone
        .save(note, &TextBlock::of("four, there"), Some(three))
        .await
        .unwrap()
        .published()
        .unwrap();
    let ours = saved_from(&off, note, Some(three), &["four", "four, here"]).await;
    let fresh = new_phrase(
        &owner.connection(),
        owner.account(),
        owner.keys().identity(),
    )
    .await;

    // Attached again, on a device that knows nothing of the first time.
    let again = Peer::connect(
        PeerConfig::new(
            &harness.url,
            fresh.clone(),
            Credentials::Token(owner.token()),
        )
        .organization(Some(owner.organization()))
        .chunker(ChunkerConfig::SMALL),
        store.clone(),
    )
    .await
    .unwrap();
    again
        .carry(
            &off,
            &[],
            &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
        )
        .await
        .unwrap();
    assert_eq!(
        again.drain(|_| false).await.unwrap(),
        [Drained::Diverged {
            block: note,
            local: ours[1],
            remote: Some(theirs)
        }]
    );
    let mut walk = be_block_store::MergeBaseWalk::new(ours[1], theirs, 64);
    assert_eq!(
        again.merge_base(&mut walk).await.unwrap(),
        be_block_store::MergeBase::Base(three)
    );
    let merged = again
        .write(
            note,
            Write::encoded(
                TextContent::CONTENT_TYPE,
                &TextBlock::of("four, there and here").encode(),
                Some(theirs),
            )
            .merging(Some(three), ours[1]),
        )
        .await
        .unwrap()
        .published()
        .unwrap();
    assert_eq!(again.pending(), refs::PendingCounts::default());

    let phone = harness.on_phrase(&owner, fresh).await;
    assert_eq!(text(&phone, note).await, "four, there and here");
    assert_eq!(
        phone.load_reached(merged).await.unwrap().parents,
        [theirs, ours[1]]
    );
    for commit in [theirs, ours[1]] {
        phone.load_reached(commit).await.unwrap();
    }
    assert_eq!(
        keys(&phone)
            .iter()
            .map(|(_, epoch)| *epoch)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4, 5],
        "each key a side made has an epoch of its own, and what is sealed next another"
    );

    harness.stop().await;
}
