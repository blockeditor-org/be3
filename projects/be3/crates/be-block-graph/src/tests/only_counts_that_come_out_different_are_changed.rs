use super::*;

/// What is to be written is only what comes out different, however often it changed in between.
#[test]
fn only_counts_that_come_out_different_are_changed() {
    let [kept, dropped, new] = [b"kept".as_slice(), b"dropped", b"new"].map(Hash::of);
    let mut refs = ObjectRefs::from_iter([(kept, 1), (dropped, 1)]);
    assert_eq!(refs.take_changed(), Vec::new(), "as they were written");

    refs.retain(&[kept, new]);
    refs.release(&[kept, dropped]);
    let changed: std::collections::BTreeMap<_, _> = refs.take_changed().into_iter().collect();
    assert_eq!(changed, [(dropped, 0), (new, 1)].into());
    assert_eq!(refs.take_changed(), Vec::new(), "taken once");
}
