use super::*;
use crate::index::{BLOCK, Tier};

#[tokio::test]
async fn a_restart_keeps_every_blob_and_result() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    let (action, output) = {
        let store = open(dir.path(), &clock, 1 << 30, 0);
        let action = action(&store, &["true"]).await;
        let output = put(&store, b"an output").await;
        store
            .put_result(action, &result_with(output))
            .await
            .expect("stored");
        // A third-party library's result, whose output is evicted last of all.
        let library = put(&store, b"a library").await;
        let mut result = result_with(library);
        result.output_files[0].path = "buck-out/v2/art/root/third-party/rust/liba.rlib".to_owned();
        let build = super::action(&store, &["rustc"]).await;
        store.put_result(build, &result).await.expect("stored");
        assert_eq!(store.state().bytes[Tier::Stable as usize], BLOCK);
        // Given to a client later than it was stored.
        clock.set(5000);
        store.get_result(&action).await.expect("held");
        store.flush();
        (action, output)
    };
    // A blob written after the index last was, as after a crash, is found on disk.
    let late = {
        let store = open(dir.path(), &clock, 1 << 30, 0);
        put(&store, b"written late").await
    };
    // When a client was last given it, which keeps it preloaded for the window, is kept too.
    clock.set(5050);
    assert_eq!(
        open(dir.path(), &clock, 1 << 30, 100).preloaded(),
        vec![action]
    );
    let store = open(dir.path(), &clock, 1 << 30, 0);
    assert_eq!(
        store.read(&output).await.as_deref(),
        Some(&b"an output"[..])
    );
    assert_eq!(
        store.read(&late).await.as_deref(),
        Some(&b"written late"[..])
    );
    let result = store.get_result(&action).await.expect("the result is held");
    assert_eq!(result.output_files[0].digest, Some(output.digest()));
    assert_eq!(store.state().results, 2);
    assert_eq!(store.state().bytes[Tier::Stable as usize], BLOCK);
}
