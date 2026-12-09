use super::*;
use crate::proto::relay;
use tokio_stream::StreamExt as _;

/// A result whose one output directory holds `file`, with `stderr`; stores its Tree and returns the result and the
/// Tree's key.
async fn result_with_directory(store: &Store, file: Key, stderr: Key) -> (re::ActionResult, Key) {
    let tree = re::Tree {
        root: Some(re::Directory {
            files: vec![re::FileNode {
                name: "file".to_owned(),
                digest: Some(file.digest()),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let tree = put(store, &tree.encode_to_vec()).await;
    let result = re::ActionResult {
        output_directories: vec![re::OutputDirectory {
            path: "out".to_owned(),
            tree_digest: Some(tree.digest()),
            ..Default::default()
        }],
        stderr_digest: Some(stderr.digest()),
        ..Default::default()
    };
    (result, tree)
}

async fn preload(channel: &Channel) -> Vec<relay::ResultWithBlobs> {
    let mut stream = relay::relay_client::RelayClient::new(channel.clone())
        .accept_compressed(tonic::codec::CompressionEncoding::Gzip)
        .preload(relay::PreloadRequest::default())
        .await
        .expect("preloads")
        .into_inner();
    let mut results = Vec::new();
    while let Some(message) = stream.next().await {
        results.extend(message.expect("a message").results);
    }
    results
}

#[tokio::test]
async fn a_relay_gets_results_with_their_trees_and_preloads_what_builds_asked_for() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    let store = open(dir.path(), &clock, 1 << 30, 100);
    let channel = serve(store.clone(), None).await;
    let action = action(&store, &["cc"]).await;
    let file = put(&store, b"an output").await;
    let stderr = put(&store, b"a warning").await;
    let (result, tree) = result_with_directory(&store, file, stderr).await;
    store.put_result(action, &result).await.expect("stored");

    // GetActionResult's answer with what a client reads next: the Tree and the stderr.
    let answer = relay::relay_client::RelayClient::new(channel.clone())
        .get_action_result(re::GetActionResultRequest {
            action_digest: Some(action.digest()),
            ..Default::default()
        })
        .await
        .expect("held")
        .into_inner();
    assert_eq!(answer.result, Some(result.clone()));
    let mut sent: Vec<Key> = answer
        .blobs
        .iter()
        .map(|blob| Key::of(&blob.data))
        .collect();
    sent.sort();
    let mut expected = vec![tree, stderr];
    expected.sort();
    assert_eq!(sent, expected);
    let missing = relay::relay_client::RelayClient::new(channel.clone())
        .get_action_result(re::GetActionResultRequest {
            action_digest: Some(Key::of(b"never run").digest()),
            ..Default::default()
        })
        .await
        .expect_err("no result");
    assert_eq!(missing.code(), tonic::Code::NotFound);

    // Inside the window since a client was given it, it is preloaded.
    clock.set(1050);
    let preloaded = preload(&channel).await;
    assert_eq!(preloaded.len(), 1);
    assert_eq!(preloaded[0].action_digest, Some(action.digest()));
    assert_eq!(preloaded[0].blobs.len(), 2);
    // A preload is not a build asking for it: past the window since the last one did, it is not preloaded.
    clock.set(1200);
    assert!(preload(&channel).await.is_empty());
    // A build asking for it again makes it one to preload.
    store.get_result(&action).await.expect("held");
    assert_eq!(preload(&channel).await.len(), 1);
    // The result given most recently comes first, though it was stored first.
    let other = super::action(&store, &["ld"]).await;
    store
        .put_result(other, &result_with(file))
        .await
        .expect("stored");
    clock.set(1300);
    store.get_result(&action).await.expect("held");
    let order: Vec<_> = preload(&channel)
        .await
        .iter()
        .map(|sent| sent.action_digest.clone())
        .collect();
    assert_eq!(order, vec![Some(action.digest()), Some(other.digest())]);
}
