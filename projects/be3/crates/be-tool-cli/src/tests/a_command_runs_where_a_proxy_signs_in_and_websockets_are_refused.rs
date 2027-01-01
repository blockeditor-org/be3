use be_type_example_counter::CounterContent;

use super::*;

/// As in a cloud environment: `be` holds no token, the proxy in front of the server adds it to each
/// request, and lets no WebSocket through.
#[tokio::test]
async fn a_command_runs_where_a_proxy_signs_in_and_websockets_are_refused() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, mut settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let token = std::mem::take(&mut settings.token);
    let proxy = proxy::injecting(harness.address, token, false).await;
    settings.server = format!("http://{proxy}");
    let be = deployed::Deployed::start(&harness, &settings).await;
    let block = block.to_string();

    assert_eq!(be.run(&[&block, "add", "2"], "").await.printed(), "");
    assert_eq!(be.run(&[&block], "").await.printed(), "2\n");
    harness.stop().await;
}
