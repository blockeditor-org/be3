use be_type_example_counter::CounterContent;

use super::*;

/// It keeps nothing once it ends, so what it could not send is gone, which it says.
#[tokio::test]
async fn a_command_whose_server_went_away_fails_and_its_edit_is_never_sent() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, mut settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let relay = be_block_fault_relay::Relay::start(harness.address);
    settings.server = relay.url();
    let be = deployed::Deployed::start(&harness, &settings).await;
    let block = block.to_string();

    let mut adding = be.talk(&[&block, "add", "-"]);
    assert_eq!(adding.says().await, "0");
    relay.offline(true);
    let ran = adding.ends("5").await;
    assert_eq!(ran.code, Some(1), "{ran:?}");
    assert!(
        ran.complained
            .contains("the command of Counter did not finish"),
        "{ran:?}"
    );
    assert!(
        ran.complained
            .contains("read the block before trying again"),
        "{ran:?}"
    );

    relay.offline(false);
    assert_eq!(be.run(&[&block], "").await.printed(), "0\n");
    harness.stop().await;
}
