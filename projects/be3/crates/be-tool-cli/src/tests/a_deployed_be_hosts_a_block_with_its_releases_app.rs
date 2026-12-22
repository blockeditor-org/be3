use std::io::{BufRead as _, BufReader, Read as _};
use std::process::Stdio;

use be_type_example_counter::CounterContent;

use super::*;

/// A `be` running, which goes with the test should it fail.
struct Hosting(std::process::Child);

impl Drop for Hosting {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A deployed `be` hosts a block (`be BLOCK host`) with nothing but its release: the root, the
/// stack's instance and the counter's app are downloaded from the mirror, and the app's host
/// component adds one to the counter, as its owner sees. Told to stop, it exits well once that
/// is saved.
#[tokio::test]
async fn a_deployed_be_hosts_a_block_with_its_releases_app() {
    tokio::task::LocalSet::new().run_until(hosted()).await;
}

async fn hosted() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    let mut hosting = be
        .command(&[&block.to_string(), "host"])
        .stderr(Stdio::piped())
        .spawn()
        .map(Hosting)
        .expect("be runs");

    // It says it hosts, or its stderr ends as it exits, saying why.
    let mut stderr = BufReader::new(hosting.0.stderr.take().unwrap());
    let (mut said, mut stderr) = tokio::task::spawn_blocking(move || {
        let mut said = String::new();
        while !said.ends_with(": Hosting here now\n") {
            assert_ne!(stderr.read_line(&mut said).unwrap(), 0, "be ended: {said}");
        }
        (said, stderr)
    })
    .await
    .unwrap();
    let mut session = crate::replica::Session::<_, CounterContent>::open(
        owner.shared_peer(),
        block,
        sources()(),
        Vec::new(),
    )
    .await
    .unwrap();
    while session.content().map(|counter| counter.root().value()) != Some(1) {
        let woken = session.next().await;
        session.handle(woken).await.unwrap();
    }
    session.close().await;

    let stopped = std::process::Command::new("kill")
        .arg(hosting.0.id().to_string())
        .status();
    assert!(stopped.expect("kill runs").success());
    let exited = tokio::task::spawn_blocking(move || {
        stderr.read_to_string(&mut said).unwrap();
        (hosting.0.wait().unwrap(), said)
    });
    let (status, said) = exited.await.unwrap();
    assert!(status.success(), "be ended with {status}: {said}");
    let downloaded = be.take_downloaded();
    for file in ["be_root.wasm", "stack.wasm", "counter.wasm"] {
        assert!(downloaded.iter().any(|read| read == file), "{downloaded:?}");
    }
    harness.stop().await;
}
