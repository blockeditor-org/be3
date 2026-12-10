use super::*;

#[tokio::test]
async fn find_missing_answers_from_what_the_server_said_it_has() {
    let (cache, _) = cache_holding(&[]);
    let server = FakeCas::holding(&["a/1", "b/2"]);
    let ask = |request: Vec<u8>| {
        let answer = server.answer(&request);
        async move { Ok(answer) }
    };
    let answer = cache
        .find_missing(
            &find_missing_request(&digests_of(&["a/1", "b/2", "c/3"])),
            ask,
        )
        .await
        .unwrap();
    assert_eq!(keys_of(&answer, 2), ["c/3"]);
    // c/3 is uploaded; then nothing about a, b or c reaches the server.
    cache.mark_present(&keys(&["c/3"]));
    server.asked.lock().unwrap().clear();
    let answer = cache
        .find_missing(&find_missing_request(&digests_of(&["a/1", "c/3"])), ask)
        .await
        .unwrap();
    assert!(answer.is_empty());
    assert!(server.asked().is_empty());
    // The other fields of the request (its instance name and digest function) go to the server as they were.
    let request = find_missing_request(&digests_of(&["d/4"]));
    let (rest, _) = split_repeated(&request, 2).unwrap();
    let forwarded = Mutex::new(Vec::new());
    cache
        .find_missing(&request, |request| {
            *forwarded.lock().unwrap() = request;
            async { Ok(Vec::new()) }
        })
        .await
        .unwrap();
    let (got, _) = split_repeated(&forwarded.lock().unwrap(), 2).unwrap();
    assert_eq!(got, rest);
}
