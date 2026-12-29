use be_type_text::TextContent;

use super::*;

/// A blank written over a head that does not open waits in the outbox, and another device saves
/// over that head before it is sent. Nothing can merge the two without the head, so the blank is
/// let go of and the block is what the other device saved. What was made on the blank is set aside.
#[tokio::test]
async fn a_reset_gives_way_to_what_another_device_saved_meanwhile() {
    let harness = Harness::start().await;
    let owner = harness.owner("resetter@example.com").await;
    let other = harness.second(&owner).await;
    let blank = NewContent::of(&TextContent::default(), owner.organization());
    let text = |bytes: &'static [u8]| NewContent {
        parts: be_lib_parts::Part::from(bytes),
        ..blank.clone()
    };
    for edited in [false, true] {
        let refs = refs::RefsDb::memory();
        let store = MemoryStore::new();
        let laptop = harness.device(&owner, &refs, &store).await;
        let block = laptop.create::<TextContent>(BlockParent::Root).await;
        let block = block.unwrap();
        let force = async |peer: &Peer<MemoryStore>, content: NewContent| {
            let saved = peer.force_update(block, TextContent::CONTENT_TYPE, &content);
            let saved = saved.await;
            let Ok(Saved::Published(head)) = saved else {
                panic!("it reached the server: {saved:?}");
            };
            head
        };
        let damaged = force(&laptop, text(b"what is damaged")).await;
        drop(laptop);

        let offline = harness.offline(&owner, &refs, &store);
        let saved = offline
            .reset(block, TextContent::CONTENT_TYPE, Some(damaged), &blank)
            .await;
        assert!(matches!(saved, Ok(Saved::Kept(_))), "{saved:?}");
        if edited {
            let typed = offline
                .force_update(block, TextContent::CONTENT_TYPE, &text(b"typed since"))
                .await;
            assert!(matches!(typed, Ok(Saved::Kept(_))), "{typed:?}");
        }
        drop(offline);
        let theirs = force(&other, text(b"theirs")).await;

        let restarted = harness.offline(&owner, &refs, &store);
        harness.reconnect(&restarted, owner.token()).await;
        let drained = restarted.drain(|_| false).await.unwrap();
        let why = Aside::Uncombined;
        let outcome = match edited {
            false => Drained::TakenBack { block, why },
            true => Drained::SetAside { block, why },
        };
        assert!(drained.contains(&outcome), "{drained:?}");
        assert_eq!(restarted.pending().operations, 0, "nothing waits");
        assert_eq!(restarted.is_unsent(block), edited);
        assert_eq!(restarted.local_head(block), Some(theirs));
        assert_eq!(restarted.remote_head(block).await.unwrap(), Some(theirs));
    }
    harness.stop().await;
}
