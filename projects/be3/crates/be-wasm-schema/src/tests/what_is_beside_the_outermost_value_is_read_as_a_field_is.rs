use super::*;

#[test]
fn what_is_beside_the_outermost_value_is_read_as_a_field_is() {
    let beside = |key| {
        let mut w = Writer::new();
        w.field(Key::new(1), "Ada").unwrap();
        w.field(key, &7u32).unwrap();
        w.into_bytes()
    };
    // A later build's field is skipped, unless a reader must understand it.
    let newer = beside(Key::new(2));
    assert_eq!(decode::<String>(&newer), Ok("Ada".into()));
    assert_eq!(
        kind(decode_canonical::<String>(&newer)),
        ErrorKind::NotCanonical
    );
    assert_eq!(
        kind(decode::<String>(&beside(Key::flagged(2, true, false)))),
        ErrorKind::NotUnderstood(2)
    );
}
