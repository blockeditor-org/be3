use be_type_example_counter::CounterContent;

use super::*;

/// A program that panics never says how it ended, so `be` names the app and says why.
#[tokio::test]
async fn a_command_that_stops_without_exiting_is_named() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    let block = block.to_string();

    let ran = be.run(&[&block, "panic"], "").await;
    assert_eq!(ran.code, Some(1), "{ran:?}");
    for told in ["it was told to", "the command of Counter did not finish"] {
        assert!(ran.complained.contains(told), "{told}: {ran:?}");
    }
    harness.stop().await;
}
