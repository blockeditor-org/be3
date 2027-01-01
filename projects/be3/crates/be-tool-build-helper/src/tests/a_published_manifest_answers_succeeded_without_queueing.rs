use super::*;

#[tokio::test]
async fn a_published_manifest_answers_succeeded_without_queueing() {
    let running = start("published").await;
    let mut published = running.fake.published.lock().unwrap();
    published.insert(COMMIT.to_owned());
    drop(published);

    let succeeded = serde_json::json!({
        "state": "succeeded",
        "manifest": {"sha256": COMMIT, "size": 3},
        "length": 0,
    });
    assert_eq!(running.ask(COMMIT).await, succeeded);
    assert_eq!(running.news(COMMIT, 0).await, succeeded);

    *running.fake.overtaken.lock().unwrap() = true;
    assert_eq!(running.ask(OTHER).await["state"], "succeeded");
    assert!(running.built().is_empty());

    running.stop().await;
}
