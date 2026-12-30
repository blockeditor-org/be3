use super::*;

#[tokio::test]
async fn a_failed_build_says_why_and_is_built_again_when_asked() {
    let mut running = start("failed").await;

    running.ask(COMMIT).await;
    running.started().await;
    running.finish(Err("buck2 failed (exit status: 3)".into()));
    let failed = running.ended(COMMIT).await;
    assert_eq!(failed["state"], "failed");
    assert_eq!(failed["error"], "buck2 failed (exit status: 3)");

    let again = running.ask(COMMIT).await;
    assert!(
        again["state"] == "queued" || again["state"] == "running",
        "{again}"
    );
    running.started().await;
    assert_eq!(running.built().len(), 2);
    running.finish(Ok(()));
    running.stop().await;
}
