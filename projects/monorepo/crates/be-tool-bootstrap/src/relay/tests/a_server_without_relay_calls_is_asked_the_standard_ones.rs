use super::*;

#[tokio::test]
async fn a_server_without_relay_calls_is_asked_the_standard_ones() {
    let result = action_result(&digest("tree", 4), &digest("stderr", 7));
    let server = FakeServer::new({
        let result = result.clone();
        move |path, _| {
            if path != GET_RESULT_PATH {
                return Reply::status(CODE_UNIMPLEMENTED);
            }
            Reply::messages(&[&result], 0, &[])
        }
    });
    let (cache, _) = cache_holding(&[]);
    let results = ActionResults::new(Arc::clone(&cache));
    for _ in 0..2 {
        let answered = through(
            &server,
            &cache,
            &results,
            GET_RESULT_PATH,
            &get_result_request(&digest("action", 10)),
        )
        .await;
        assert_eq!(answered.message(), result);
    }
    // It asks the relay call once, then only the standard one; and a preload, never.
    let upstream: Arc<dyn Upstream> = server.clone();
    results.maybe_preload(&upstream, HeaderMap::new(), true);
    tokio::task::yield_now().await;
    assert_eq!(
        server.calls(),
        [RELAY_RESULT_PATH, GET_RESULT_PATH, GET_RESULT_PATH]
    );
}
