use super::*;

#[test]
fn a_pending_upload_is_waited_for_only_until_its_deadline() {
    let (cache, _) = cache_holding(&[]);
    cache.claim(&keys(&["z/1"]));
    let _upload = cache.uploading(keys(&["z/1"]));
    cache.clock.advance(PENDING_FOR + Duration::from_secs(1));
    let (ask, waits) = cache.claim(&keys(&["z/1"]));
    assert_eq!(
        (ask.len(), waits.len()),
        (1, 0),
        "an upload past its deadline should be taken over"
    );
}
