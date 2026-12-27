use be_type_text::{TextBlock, TextContent};

use super::*;

/// A text opens on the commit this device has while the server is slow to answer its join, and
/// a word is typed in the middle. Meanwhile another device typed before it and its session
/// started over, which counts the text's positions anew. The join is answered, and the word is
/// where it was typed.
#[test]
fn text_typed_before_its_join_is_answered_lands_where_it_was_typed() {
    with_devices(
        true,
        true,
        be_block_client::Clock::real(),
        |peer, laptop, relay, shared, _| async move {
            let laptop = Arc::new(laptop.expect("the laptop signed in"));
            let relay = relay.expect("a relay");
            let block = peer
                .create::<TextContent>(BlockParent::Root)
                .await
                .expect("the text is made");
            peer.save(block, &TextBlock::of("one two three"), None)
                .await
                .expect("the text is published");

            let heard = Arc::new(Mutex::new(Quiet::default()));
            let clock = be_block_client::Clock::manual();
            let mut others = Replicas::new(test_modules(clock.clone()).await);
            others.restart_limits.lower(block, 1);
            others
                .open((&laptop, &heard), block, TextContent::CONTENT_TYPE, true)
                .await
                .expect("the text opens");
            let mut mirror =
                attach_mirror::<TextContent>(&laptop, &heard, &mut others, block, 3).await;
            type_at_start(&mut others, block, 3, &mut mirror, "zero ");
            while others
                .status(block)
                .is_none_or(|status| status.positions.restarts == 0)
            {
                clock.advance(std::time::Duration::from_millis(
                    be_sdk_type_guest::QUIET_INTERVAL,
                ));
                others.modules.tick_due();
                step(&laptop, &heard, &mut others).await;
            }

            relay.hold_answers(true);
            let clock = be_block_client::Clock::manual();
            let mut replicas = Replicas::new(test_modules(clock.clone()).await);
            {
                let ctx = (&peer, &shared);
                let mut opening =
                    std::pin::pin!(replicas.open(ctx, block, TextContent::CONTENT_TYPE, true));
                loop {
                    tokio::select! {
                        biased;
                        opened = &mut opening => break opened.expect("the text opens"),
                        () = tokio::task::yield_now() => clock.advance(crate::EARLY_OPEN),
                    }
                }
            }
            assert!(replicas.joining(), "it opened before its join was answered");
            let mut mirror =
                attach_mirror::<TextContent>(&peer, &shared, &mut replicas, block, 7).await;
            let shown = mirror.content().expect("it shows the text");
            assert_eq!(TextBlock::text(shown), "one two three");
            let typed = TextBlock::insert(shown, 9, 8, b"and ").expect("there is a place");
            let message = mirror.operate(None, typed).expect("it has content");
            relay.hold_answers(false);
            replicas.join_answered().await;
            // The replica has yet to number the word as the join opens it again.
            replicas.relay_from_editor(block, 7, message.encode(), std::time::Instant::now());
            pump_until(&peer, &shared, &mut replicas, "took the word", |held| {
                held.status(block)
                    .is_some_and(|status| status.positions.restarts > 0 && status.taken > 0)
            })
            .await;
            assert_eq!(
                text_of(&peer, &shared, &mut replicas, block).await,
                "zero one two and three"
            );
        },
    );
}
