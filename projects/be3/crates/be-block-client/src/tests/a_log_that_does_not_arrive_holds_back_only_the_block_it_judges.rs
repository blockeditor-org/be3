use super::*;

/// The server never answers a read of the team's log, though it answers all else. An entry and
/// an edit whose key that log judges wait, having waited for it once between them, and what
/// waits of another block is sent.
#[tokio::test]
async fn a_log_that_does_not_arrive_holds_back_only_the_block_it_judges() {
    // Unsure whether the team's log holds its revocation, the device reads it before it sends.
    let lost = LostRevocation::start().await;
    let device = &lost.tablet;
    device
        .append(
            lost.note,
            "test.app",
            b"said",
            be_block_content::Along::default(),
        )
        .await
        .unwrap();
    device
        .save(lost.note, &TextBlock::of("after"), lost.before)
        .await
        .unwrap();
    let mine = device
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    device
        .save(mine, &TextBlock::of("mine"), None)
        .await
        .unwrap();

    let clock = Clock::manual();
    let (connection, signed_in) = Connection::connect(
        &lost.relay.url(),
        &clock,
        &Credentials::Token(lost.token.clone()),
    )
    .await
    .unwrap();
    device.attach(connection, signed_in.token.0).await.unwrap();
    let team = lost.team;
    let reads_the_log = move |method: be_wasm_ops::MethodId, args: &[u8]| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                .is_some_and(|asked| {
                    matches!(
                        asked.query,
                        be_block_protocol::Query::Log { log: Some(log), .. } if log == team
                    )
                })
    };
    lost.relay
        .hold_requests_at(std::sync::Arc::new(reads_the_log));
    let mut reads = lost.relay.count(reads_the_log);
    let drained = {
        let mut draining = std::pin::pin!(device.drain(|_| false));
        tokio::select! {
            read = reads.wait_for(|reads| *reads > 0) => {
                read.unwrap();
            }
            drained = &mut draining => panic!("the drain never read the log: {drained:?}"),
        }
        clock.advance(crate::peer::LOG_READ_LIMIT);
        // Takes the step that gives the read up before the server is let answer.
        tokio::select! {
            biased;
            drained = &mut draining => drained,
            () = std::future::ready(()) => {
                lost.relay.hold_requests(false);
                draining.await
            }
        }
    }
    .unwrap();
    let failed = |outcome: &&Drained| matches!(outcome, Drained::Failed { block, .. } if *block == lost.note);
    assert_eq!(drained.iter().filter(failed).count(), 2, "{drained:?}");
    assert!(
        drained
            .iter()
            .any(|outcome| matches!(outcome, Drained::Published { block, .. } if *block == mine)),
        "{drained:?}"
    );
    assert_eq!(*reads.borrow(), 1, "waited for the same log again");

    // Answered the next time, it judges them, and they are sent.
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.pending().operations, 0);
    let admin = lost.harness.second(device).await;
    assert_eq!(text(&admin, lost.note).await, "after");
    assert_eq!(text(&admin, mine).await, "mine");
    assert_eq!(admin.read_log(lost.note, 0, 10).await.unwrap().head.size, 1);

    lost.stop().await;
}
