use super::*;

#[tokio::test]
async fn a_result_not_preloaded_comes_with_its_blobs_in_one_call() {
    let (action, tree) = (digest("action", 10), digest("tree", 4));
    let result = action_result(&tree, &digest("stderr", 7));
    let server = FakeServer::new({
        let (action, tree, result) = (action.clone(), tree.clone(), result.clone());
        move |path, body| {
            assert_eq!(path, RELAY_RESULT_PATH, "the server was called on {path}");
            let messages = split_messages(body).unwrap().unwrap();
            if first_bytes_field(messages[0], 2).unwrap() != action {
                return Reply::status(CODE_NOT_FOUND);
            }
            Reply::messages(
                &[&result_with_blobs(
                    &action,
                    &result,
                    &[blob_message(&tree, "TREE")],
                )],
                0,
                &[],
            )
        }
    });
    let (cache, _) = cache_holding(&[]);
    let results = ActionResults::new(Arc::clone(&cache));
    let answered = through(
        &server,
        &cache,
        &results,
        GET_RESULT_PATH,
        &get_result_request(&action),
    )
    .await;
    assert_eq!(answered.message(), result);
    let read = through(
        &server,
        &cache,
        &results,
        BATCH_READ_PATH,
        &batch_read_request(&[tree]),
    )
    .await;
    assert_eq!(blobs_read(&read.message())["tree/4"], "TREE");
    // A miss is the server's answer, and is not kept: asking again asks the server again.
    for _ in 0..2 {
        let answered = through(
            &server,
            &cache,
            &results,
            GET_RESULT_PATH,
            &get_result_request(&digest("unknown", 3)),
        )
        .await;
        assert_eq!(answered.status(), Some(CODE_NOT_FOUND.to_string()));
    }
    assert_eq!(server.calls().len(), 3);
}
