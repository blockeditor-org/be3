use super::*;

#[test]
fn malformed_input_is_refused() {
    // Nothing at all, a number cut short, and a value given twice.
    assert_eq!(kind(decode::<u32>(&[])), ErrorKind::Missing);
    assert_eq!(kind(decode::<u32>(&[0x12, 1])), ErrorKind::Truncated);
    assert_eq!(
        kind(decode::<u32>(&[0x11, 1, 0x11, 1])),
        ErrorKind::Repeated(1)
    );
    assert_eq!(
        kind(decode::<bool>(&outermost(Wire::Fixed8, &[2]))),
        ErrorKind::OutOfRange
    );
    assert_eq!(
        kind(decode::<char>(&outermost(
            Wire::Fixed32,
            &0xd800u32.to_le_bytes()
        ))),
        ErrorKind::OutOfRange
    );
    assert_eq!(
        kind(decode::<String>(&outermost(Wire::Bytes, &[0xff]))),
        ErrorKind::Utf8
    );
    let person = |fields: &[u8]| kind(decode::<PersonV1>(&outermost(Wire::Message, fields)));
    // PersonV1's name (field 1) as a byte, not a string.
    assert_eq!(
        person(&[0x11, 1]),
        ErrorKind::Wire {
            expected: Wire::Bytes,
            found: Wire::Fixed8
        }
    );
    // Its age (field 2, a byte) twice.
    assert_eq!(person(&[0x21, 1, 0x21, 2]), ErrorKind::Repeated(2));
    // A name claiming five bytes, with one there.
    assert_eq!(person(&[0x17, 5, b'a']), ErrorKind::Truncated);
    // A spare wire type, as a field's and as a list's items', and a spare type of packed numbers.
    assert_eq!(person(&[0x1c]), ErrorKind::UnknownForm);
    assert_eq!(
        kind(decode::<Vec<u16>>(&outermost(Wire::List, &[12, 0]))),
        ErrorKind::UnknownForm
    );
    assert_eq!(
        kind(decode::<Vec<u16>>(&outermost(Wire::Packed, &[14]))),
        ErrorKind::UnknownForm
    );
    // A long key that never ends, id zero, and long keys that are not the
    // shortest: field 3 with no flag, and field 16 with a byte of nothing after it.
    for key in [
        &[0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff][..],
        &[0x01, 0, 1],
        &[0x01, 3 << 2, 1],
        &[0x01, 0xc0, 0x00, 1],
    ] {
        assert_eq!(person(key), ErrorKind::BadKey, "{key:x?}");
    }
    assert_eq!(
        kind(decode::<[u8; 2]>(&bytes(&[1u8, 2, 3]))),
        ErrorKind::OutOfRange
    );
    assert_eq!(
        kind(decode::<Vec<u16>>(&outermost(
            Wire::Packed,
            &[Number::U16 as u8, 1, 2, 3]
        ))),
        ErrorKind::Truncated
    );
    let mut w = Writer::new();
    w.list_header(Wire::Message, 2);
    for _ in 0..2 {
        w.length(Wire::Message, |w| w.field(Key::new(1), "k"))
            .unwrap();
    }
    assert_eq!(
        kind(decode::<BTreeMap<String, u32>>(&outermost(
            Wire::List,
            &w.into_bytes()
        ))),
        ErrorKind::RepeatedKey
    );
}
