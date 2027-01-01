use be_type_example_counter::CounterContent;

use super::*;

/// The account loses Edit while the command holds the block open, and hears of it too late.
#[tokio::test]
async fn a_command_whose_edit_the_server_refuses_fails() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, mut settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let secret = be_block_keys::RecoveryPhrase::parse(&settings.phrase)
        .unwrap()
        .secret();
    let account = crate::session::connect(&settings).await.unwrap().account();
    let relay = be_block_fault_relay::Relay::start(harness.address);
    settings.server = relay.url();
    let be = deployed::Deployed::start(&harness, &settings).await;
    let id = block.to_string();

    let mut adding = be.talk(&[&id, "add", "-"]);
    assert_eq!(adding.says().await, "0");
    // It hears of the access it lost only once its edit is on its way.
    relay.hold_answers(true);
    owner
        .peer()
        .share(
            block,
            account,
            be_block_graph::Access::View,
            &secret.identity(),
        )
        .await
        .unwrap();
    let heard = relay.heard();
    let (ran, ()) = tokio::join!(adding.ends("5"), async {
        relay.heard_beyond(heard).await;
        relay.hold_answers(false);
    });
    assert_eq!(ran.code, Some(1), "{ran:?}");
    assert_ne!(ran.complained, "");
    assert_eq!(be.run(&[&id], "").await.printed(), "0\n");

    // One that knows it may only view it makes no edit, and fails for that.
    let viewing = be.run(&[&id, "add", "5"], "").await;
    assert_eq!(viewing.code, Some(1), "{viewing:?}");
    assert!(viewing.complained.contains("may only view"), "{viewing:?}");
    harness.stop().await;
}
