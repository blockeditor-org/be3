use super::*;

#[test]
fn an_upload_under_way_is_waited_for_past_the_start_deadline() {
    let (cache, _) = cache_holding(&[]);
    cache.claim(&keys(&["big/9"]));
    cache.clock.advance(START_FOR / 2);
    let _upload = cache.uploading(keys(&["big/9"]));
    cache.clock.advance(START_FOR);
    let (ask, waits) = cache.claim(&keys(&["big/9"]));
    assert_eq!(
        (ask.len(), waits.len()),
        (0, 1),
        "want to wait for the upload under way"
    );
}
