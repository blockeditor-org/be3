use super::*;

/// A job of a batch let go of may first ask for the database on its blocking thread only after the
/// batch's end took the database, which nothing gives back: it fails, rather than hold its thread,
/// and a shutdown of the runtime, forever.
#[test]
fn a_job_that_starts_once_its_batch_ended_fails_instead_of_waiting() {
    let directory = std::env::temp_dir().join(format!("be-server-test-{}", Uuid::new_v4()));
    let store = ServerStore::open(&directory).unwrap();
    // Its own, left behind if the job never ends, which dropping one would wait for.
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let late = runtime.block_on(async {
        let held = store
            .batch(async { Ok::<_, ServerError>(BATCH.with(Arc::clone)) })
            .await
            .unwrap();
        let job = in_batch(&store, &held, |_| Ok(()));
        tokio::time::timeout(std::time::Duration::from_secs(30), job).await
    });
    runtime.shutdown_background();
    let _ = std::fs::remove_dir_all(&directory);
    let late = late.expect("the job waits for a database nothing gives back");
    assert!(late.is_err(), "the job ran outside its batch");
}
