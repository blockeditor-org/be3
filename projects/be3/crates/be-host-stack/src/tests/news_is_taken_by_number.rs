use super::*;

use crate::seen::NewsQueue;

/// A hosted block's news (`Seen::member_news`) is kept by block and number: taking some leaves
/// the rest and other blocks' alone.
#[test]
fn news_is_taken_by_number() {
    let (one, two) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut queue = NewsQueue::default();
    for said in 0..1000u32 {
        queue.push(one, said);
    }
    queue.push(two, 7);
    assert_eq!((queue.len(one), queue.len(two)), (1000, 1));

    let (news, last) = queue.of(one).expect("the block has news");
    assert_eq!(news.len(), 1000);
    assert_eq!(*news[999], 999);
    queue.took(one, last - 500);
    assert_eq!(queue.len(one), 500);
    assert_eq!(*queue.of(one).expect("half is left").0[0], 500);
    assert_eq!(queue.of(two).map(|(news, _)| news.len()), Some(1));

    queue.clear(one);
    assert_eq!(queue.len(one), 0);
    assert!(queue.of(one).is_none());
}
