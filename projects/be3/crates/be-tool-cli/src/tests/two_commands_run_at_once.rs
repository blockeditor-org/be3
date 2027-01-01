use be_type_example_counter::CounterContent;

use super::*;

/// Each is a device of its own, so two that hold one block open at once both edit it.
#[tokio::test]
async fn two_commands_run_at_once() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    let block = block.to_string();

    let (mut first, mut second) = (
        be.talk(&[&block, "add", "-"]),
        be.talk(&[&block, "add", "-"]),
    );
    assert_eq!(
        (first.says().await, second.says().await),
        ("0".into(), "0".into())
    );
    let (first, second) = tokio::join!(first.ends("2"), second.ends("3"));
    assert_eq!(
        (first.printed(), second.printed()),
        (String::new(), String::new())
    );
    assert_eq!(be.run(&[&block], "").await.printed(), "5\n");
    harness.stop().await;
}
