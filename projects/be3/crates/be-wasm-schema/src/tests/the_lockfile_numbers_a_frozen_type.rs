use super::*;

#[test]
fn the_lockfile_numbers_a_frozen_type() {
    // schema.lock gives y id 1 and x id 2, though x comes first in the source: each key is the
    // id shifted past the wire type (1, a byte).
    let point = FrozenPoint {
        x: 1,
        y: 2,
        label: None,
    };
    let encoded = outermost(Wire::Message, &[0x11, 2, 0x21, 1]);
    assert_eq!(bytes(&point), encoded);
    assert_eq!(decode::<FrozenPoint>(&encoded), Ok(point));
    assert!(<FrozenPoint as Encode>::FROZEN);
    assert!(!<PersonV1 as Encode>::FROZEN);
}
