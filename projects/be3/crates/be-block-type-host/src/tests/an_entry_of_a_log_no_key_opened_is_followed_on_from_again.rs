use super::*;

/// What a replica was handed of a log counts up to the first entry that opened to nothing, so
/// following the log on from there reads it again, which asks for its key: one that came late
/// shows the entry after all. One redacted is no such entry.
#[test]
fn an_entry_of_a_log_no_key_opened_is_followed_on_from_again() {
    use be_block_content::Signer;
    let item = |seq, payload: Option<&[u8]>, signer| be_block_content::LogItem {
        seq,
        id: Uuid::from_u128(u128::from(seq)),
        author: Uuid::nil(),
        arrival: 0,
        payload: payload.map(<[u8]>::to_vec),
        signer,
        imported: None,
    };
    let page = [
        item(4, Some(b"said"), Signer::Unknown),
        item(5, None, Signer::Redacted),
        item(6, None, Signer::Unknown),
        item(7, Some(b"said"), Signer::Unknown),
    ];
    let places = crate::replicas::places;
    assert_eq!(places(9, &page), Some((4, 6)));
    assert_eq!(places(9, &page[..2]), Some((4, 6)));
    assert_eq!(places(9, &page[3..]), Some((7, 8)));
    assert_eq!(places(9, &[]), None);
    assert_eq!(places(0, &[]), Some((0, 0)));
}
