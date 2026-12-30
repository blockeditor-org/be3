use super::*;

#[tokio::test]
async fn the_position_counts_the_builds_ahead() {
    let mut running = start("position").await;

    running.ask(COMMIT).await;
    assert_eq!(running.started().await, COMMIT);
    assert_eq!(running.ask(OTHER).await["position"], 1);
    assert_eq!(running.ask(THIRD).await["position"], 2);

    running.finish(Ok(()));
    assert_eq!(running.started().await, OTHER);
    assert_eq!(running.ask(THIRD).await["position"], 1);
    running.finish(Ok(()));
    assert_eq!(running.started().await, THIRD);
    running.finish(Ok(()));
    assert_eq!(running.ended(THIRD).await["state"], "succeeded");
    assert_eq!(running.built(), [COMMIT, OTHER, THIRD]);

    running.stop().await;
}
