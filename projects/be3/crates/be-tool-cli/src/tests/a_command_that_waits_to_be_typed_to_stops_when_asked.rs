use be_type_example_counter::CounterContent;

use super::*;

/// Ctrl-C ends a command as it ends `be BLOCK host`, though it waits for its standard input.
#[tokio::test]
async fn a_command_that_waits_to_be_typed_to_stops_when_asked() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    let block = block.to_string();

    let mut adding = be.talk(&[&block, "add", "-"]);
    assert_eq!(adding.says().await, "0");
    let stopped = std::process::Command::new("kill")
        .arg(adding.id().to_string())
        .status();
    assert!(stopped.expect("kill runs").success());
    let ran = adding.stops().await;
    assert_eq!(ran.code, Some(1), "{ran:?}");
    assert!(ran.complained.contains("it was stopped"), "{ran:?}");
    harness.stop().await;
}
