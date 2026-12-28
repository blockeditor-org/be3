use super::*;
use crate::freeze::frozen;

/// What makes a snapshot and what checks one keep up with the server while none is kept, or while
/// the kept ones are of older servers.
#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_made_now_serves_what_it_held() {
    install();
    // On a stack as large as the example's, a program's own.
    let made = std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(|| frozen("now"))
        .unwrap();
    let made = tokio::task::spawn_blocking(|| made.join().unwrap());
    let (snapshot, files) = made.await.unwrap().unwrap();
    // Too large for a test's stack.
    Box::pin(every_snapshot_of_a_servers_data_still_serves_what_it_held::check(&snapshot, &files))
        .await;
}
