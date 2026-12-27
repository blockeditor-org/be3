use super::*;
use crate::large::{Larges, key};

/// Given again once it is gone, it is written again.
#[test]
fn a_large_frame_two_guests_name_goes_with_the_last_of_them() {
    let larges = Larges::default();
    let frame = vec![7; 100_000];
    let key = key(&frame);
    let named = BTreeSet::from([key]);
    assert!(larges.keep(key, &frame) && larges.keep(key, &frame));
    larges.settle(&named);
    assert_eq!(larges.take().len(), 1, "once for both");
    larges.wrote(key, 10);

    let (gone, _) = larges.let_go(named.clone());
    assert!(gone.is_empty() && larges.written(key), "one still names it");
    let (gone, _) = larges.let_go(named.clone());
    assert!(gone == named && !larges.written(key));

    assert!(larges.keep(key, &frame));
    larges.settle(&named);
    assert_eq!(larges.take().len(), 1, "the disk holds it no more");
}
