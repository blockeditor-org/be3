use be_block_content::Part;
use be_block_graph::Access;
use be_block_protocol::Listing;
use be_type_text::TextContent;

use super::*;

/// A blank written over a head that does not open waits in the outbox as one told whole: sent
/// after a restart, it needs nothing of that head, and what it referenced goes. So too where the
/// commit itself is what does not open, and where the blank is sealed again, as someone lost
/// access meanwhile.
#[tokio::test]
async fn a_reset_kept_in_the_outbox_lands_after_a_restart() {
    let harness = Harness::start().await;
    let owner = harness.owner("resetter@example.com").await;
    let guest = harness.member(&owner, "guest@example.com").await;
    let identity = owner.verified_identity(guest.account()).unwrap();
    for (commit, lowered) in [(false, false), (true, false), (true, true)] {
        lands(&harness, &owner, (&guest, &identity), commit, lowered).await;
    }
    harness.stop().await;
}

async fn lands(
    harness: &Harness,
    owner: &Peer<MemoryStore>,
    (guest, identity): (&Peer<MemoryStore>, &be_block_keys::PublicIdentity),
    commit: bool,
    lowered: bool,
) {
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(owner, &refs, &store).await;
    let block = laptop.create::<TextContent>(BlockParent::Root).await;
    let block = block.unwrap();
    let share = laptop.share(block, guest.account(), Access::Edit, identity);
    share.await.unwrap();
    let blank = NewContent::of(&TextContent::default(), laptop.organization());
    let content = NewContent {
        parts: Part::node(vec![
            Part::from(b"what is".as_slice()),
            Part::from(b" damaged".as_slice()),
        ]),
        references: vec![block],
        ..blank.clone()
    };
    let saved = laptop
        .force_update(block, TextContent::CONTENT_TYPE, &content)
        .await;
    let Ok(Saved::Published(head)) = saved else {
        panic!("the head reached the server: {saved:?}");
    };
    let loaded = laptop.load_head(block, head).await.unwrap();
    let object = match commit {
        true => head.hash(),
        false => loaded.manifest.root.expect("it has content").hash(),
    };
    drop(laptop);

    let store = Damaged { store, object };
    let offline = harness.offline(owner, &refs, &store);
    let saved = offline
        .reset(block, TextContent::CONTENT_TYPE, Some(head), &blank)
        .await;
    let Ok(Saved::Kept(reset)) = saved else {
        panic!("it waits in the outbox: {saved:?}");
    };
    drop(offline);
    if lowered {
        owner.refresh_keys(None).await.unwrap();
        let share = owner.share(block, guest.account(), Access::View, identity);
        share.await.unwrap();
    }

    let restarted = harness.offline(owner, &refs, &store);
    harness.reconnect(&restarted, owner.token()).await;
    restarted.drain(|_| false).await.unwrap();
    assert_eq!(restarted.pending().operations, 0, "the commit published");
    let landed = restarted.remote_head(block).await.unwrap();
    assert_eq!(landed == Some(reset), !lowered, "sealed again");
    assert_eq!(landed, restarted.local_head(block));
    restarted.fetch_history(landed.unwrap()).await.unwrap();
    let listed = restarted.list(Listing::References(block)).await;
    assert_eq!(listed.unwrap(), []);
}
