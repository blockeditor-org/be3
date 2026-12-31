use super::*;

#[tokio::test]
async fn a_result_is_forgotten_with_a_blob_it_names() {
    let (action, tree) = (digest("action", 10), digest("tree", 4));
    let result = action_result(&tree, &digest("stderr", 7));
    let sent = result_with_blobs(&action, &result, &[blob_message(&tree, "TREE")]);
    let server = FakeServer::new({
        let sent = sent.clone();
        move |_, _| Reply::messages(&[&sent], 0, &[])
    });
    let (cache, _) = cache_holding(&[]);
    let results = ActionResults::new(Arc::clone(&cache));
    let forgetting = Arc::clone(&results);
    *cache.on_forget.lock().unwrap() = Some(Box::new(move |keys| forgetting.forget_naming(keys)));
    results.keep(&[&sent]).unwrap();
    // The server said it lacks the Tree: the result naming it is asked of the server again.
    cache.forget("the test", &keys(&["tree/4"]));
    assert!(
        results.result("action/10").is_none(),
        "a result naming a blob the server lacks is still answered"
    );
    through(
        &server,
        &cache,
        &results,
        GET_RESULT_PATH,
        &get_result_request(&action),
    )
    .await
    .message();
    assert_eq!(server.calls().len(), 1);
    // The cycle the test made between the two.
    cache.on_forget.lock().unwrap().take();
}
