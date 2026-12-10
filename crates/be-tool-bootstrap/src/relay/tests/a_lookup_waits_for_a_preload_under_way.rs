use super::*;

#[tokio::test]
async fn a_lookup_waits_for_a_preload_under_way() {
    let action = digest("action", 10);
    let result = action_result(&digest("tree", 4), &digest("stderr", 7));
    let (release, released) = tokio::sync::watch::channel(false);
    let server = FakeServer::waiting({
        let (action, result) = (action.clone(), result.clone());
        move |path, _| {
            assert_eq!(path, PRELOAD_PATH, "the server was called on {path}");
            let reply = Reply::messages(
                &[&bytes_field(
                    Vec::new(),
                    1,
                    &result_with_blobs(&action, &result, &[]),
                )],
                0,
                &[],
            );
            let mut released = released.clone();
            Box::pin(async move {
                let _ = released.wait_for(|released| *released).await;
                reply
            })
        }
    });
    let (cache, _) = cache_holding(&[]);
    let results = ActionResults::new(Arc::clone(&cache));
    let upstream: Arc<dyn Upstream> = server.clone();
    results.maybe_preload(&upstream, HeaderMap::new(), true);
    let lookup = tokio::spawn({
        let (server, cache, results) = (
            Arc::clone(&server),
            Arc::clone(&cache),
            Arc::clone(&results),
        );
        async move {
            through(
                &server,
                &cache,
                &results,
                GET_RESULT_PATH,
                &get_result_request(&action),
            )
            .await
            .message()
        }
    });
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    release.send(true).unwrap();
    assert_eq!(lookup.await.unwrap(), result);
}
