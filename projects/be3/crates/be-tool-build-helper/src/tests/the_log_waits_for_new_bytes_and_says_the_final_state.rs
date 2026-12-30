use super::*;

#[tokio::test]
async fn the_log_waits_for_new_bytes_and_says_the_final_state() {
    let mut running = start("log").await;

    running.ask(COMMIT).await;
    running.started().await;
    let building = format!("building {COMMIT}\n");
    let first = running.news(COMMIT, 0).await;
    assert_eq!(first["state"], "running");
    assert_eq!(first["log"], building);
    assert_eq!(first["length"], building.len());

    let from = building.len() as u64;
    let (next, ()) = tokio::join!(running.news(COMMIT, from), async {
        running.finish(Ok(()));
    });
    assert_eq!(next["log"], "done\n");

    let ended = running.ended(COMMIT).await;
    assert_eq!(ended["state"], "succeeded");
    let logs = fs::read_dir(running.directory.join("state/logs")).unwrap();
    assert_eq!(logs.count(), 0, "nobody reads the log of what was built");

    running.stop().await;
}
