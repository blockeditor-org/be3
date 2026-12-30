use super::*;

#[tokio::test]
async fn asking_twice_queues_one_build() {
    let mut running = start("twice").await;

    running.ask(COMMIT).await;
    running.started().await;
    assert_eq!(running.ask(COMMIT).await["state"], "running");
    running.finish(Ok(()));
    let ended = running.ended(COMMIT).await;
    assert_eq!(ended["state"], "succeeded");
    assert_eq!(ended["manifest"]["size"], 3);
    assert_eq!(running.ask(COMMIT).await["state"], "succeeded");
    assert_eq!(running.built(), [COMMIT]);

    running.stop().await;
}
