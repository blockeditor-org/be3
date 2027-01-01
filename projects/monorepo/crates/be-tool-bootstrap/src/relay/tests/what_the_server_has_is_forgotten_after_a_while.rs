use super::*;

#[test]
fn what_the_server_has_is_forgotten_after_a_while() {
    let (cache, _) = cache_holding(&["p/1"]);
    assert!(
        cache.claim(&keys(&["p/1"])).0.is_empty(),
        "a blob the server just took was asked about"
    );
    cache.clock.advance(PRESENT_FOR + Duration::from_secs(1));
    assert_eq!(
        cache.claim(&keys(&["p/1"])).0.len(),
        1,
        "a blob remembered past PRESENT_FOR was not asked about again"
    );
}
