use super::*;

#[test]
fn a_stream_that_repeats_its_parts_without_end_is_refused() {
    let mut below = part(Wire::Bytes, &[7; 1024]);
    let mut parts = vec![below.clone()];
    for _ in 0..40 {
        let part = part(Wire::Parts, &names(Wire::Bytes, &[&below, &below]));
        parts.push(part.clone());
        below = part;
    }
    parts.push(root_of(names(Wire::Bytes, &[&below])));
    parts.reverse();
    assert!(
        crate::parts::read_within(&parts.concat(), 1 << 20).is_err(),
        "doubling at every level would join 2^40 KiB"
    );
}
