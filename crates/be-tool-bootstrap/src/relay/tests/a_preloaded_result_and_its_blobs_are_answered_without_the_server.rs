use super::*;

#[tokio::test]
async fn a_preloaded_result_and_its_blobs_are_answered_without_the_server() {
    let (action, tree, stderr) = (digest("action", 10), digest("tree", 4), digest("stderr", 7));
    let result = action_result(&tree, &stderr);
    let preloaded = result_with_blobs(
        &action,
        &result,
        &[
            blob_message(&tree, "TREE"),
            blob_message(&stderr, "warning"),
        ],
    );
    let server = FakeServer::new(move |path, body| match path {
        PRELOAD_PATH => Reply::framed(gzipped(&bytes_field(Vec::new(), 1, &preloaded))),
        BATCH_READ_PATH => {
            // Asked only for what was not preloaded.
            let messages = split_messages(body).unwrap().unwrap();
            let (_, asked) = split_repeated(messages[0], 2).unwrap();
            assert_eq!(
                asked.len(),
                1,
                "the server was asked for blobs it sent ahead"
            );
            let entry = bytes_field(blob_message(&digest("other", 5), "OTHER"), 3, &[]);
            Reply::messages(&[&bytes_field(Vec::new(), 1, &entry)], 0, &[])
        }
        _ => panic!("the server was called on {path}"),
    });
    let (cache, _) = cache_holding(&[]);
    let results = ActionResults::new(Arc::clone(&cache));
    let upstream: Arc<dyn Upstream> = server.clone();
    let (count, _, error) = results.preload(&upstream, HeaderMap::new()).await;
    assert_eq!((count, error), (1, None));

    let answered = through(
        &server,
        &cache,
        &results,
        GET_RESULT_PATH,
        &get_result_request(&action),
    )
    .await;
    assert_eq!(answered.message(), result, "not the preloaded result");
    let read = through(
        &server,
        &cache,
        &results,
        BATCH_READ_PATH,
        &batch_read_request(&[tree.clone(), stderr]),
    )
    .await;
    let read = blobs_read(&read.message());
    assert_eq!(
        (read["tree/4"].as_str(), read["stderr/7"].as_str()),
        ("TREE", "warning")
    );
    // One preloaded blob and one that was not: the server is asked for the other alone, and the answers are merged.
    let read = through(
        &server,
        &cache,
        &results,
        BATCH_READ_PATH,
        &batch_read_request(&[tree, digest("other", 5)]),
    )
    .await;
    let read = blobs_read(&read.message());
    assert_eq!(
        (read["tree/4"].as_str(), read["other/5"].as_str()),
        ("TREE", "OTHER")
    );
    assert_eq!(server.calls(), [PRELOAD_PATH, BATCH_READ_PATH]);
    // What the result names, the server holds: FindMissingBlobs about it is answered here.
    assert!(
        cache.holds("tree/4"),
        "the preloaded result's Tree is not taken to be held"
    );
}
