use super::*;

/// A key asked for as the connection dropped was never answered, so it isn't taken for one this
/// account may not have: the next read asks again rather than find the block locked.
#[tokio::test]
async fn keys_asked_for_as_the_connection_dropped_are_asked_for_again() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let device = harness.second(&owner).await;
    let note = note(&owner).await;
    owner
        .save(note, &TextBlock::of("written"), None)
        .await
        .unwrap();
    let listed = vec![device.summary(note).await.unwrap()];

    device.detach();
    for _ in 0..2 {
        let asked = device.learn(&listed).await;
        assert!(asked.is_err_and(|error| error.is_unreachable()));
    }

    harness.reconnect(&device, device.token()).await;
    assert_eq!(text(&device, note).await, "written");

    harness.stop().await;
}
