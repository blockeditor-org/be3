use super::*;

/// A result is a message of one field, the value (1) or the error (2): each reads back, a
/// unit value is a key alone, anything else is refused, and its descriptor names both.
#[test]
fn a_result_is_a_value_or_an_error() {
    let ok: Result<u32, String> = Ok(7);
    let err: Result<u32, String> = Err("no".into());
    for value in [ok.clone(), err.clone()] {
        assert_eq!(
            decode_canonical::<Result<u32, String>>(&bytes(&value)),
            Ok(value)
        );
    }
    let unit: Result<(), String> = Ok(());
    assert_eq!(decode::<Result<(), String>>(&bytes(&unit)), Ok(unit));

    // Variant 3 is neither.
    let mut w = Writer::new();
    w.empty(Key::new(3));
    assert_eq!(
        kind(decode::<Result<(), String>>(&outermost(
            Wire::Message,
            &w.into_bytes()
        ))),
        ErrorKind::UnknownVariant(3)
    );

    let descriptor = Descriptor::of::<Result<u32, String>>();
    assert_eq!(descriptor.root.to_string(), "result<u32, text>");
    assert_eq!(
        Shape::parse("result<u32, text>"),
        Ok(descriptor.root.clone())
    );
    assert!(!descriptor.optional(&descriptor.root));

    // The value may widen as a field's does; an older build refuses a wider one.
    assert!(compatible(&descriptor, &Descriptor::of::<Result<u64, String>>()).is_empty());
    assert_eq!(decode::<Result<u64, String>>(&bytes(&ok)), Ok(Ok(7)));
    assert!(!compatible(&descriptor, &Descriptor::of::<Result<u32, u8>>()).is_empty());
    assert_eq!(
        Result::<u32, String>::examples(1),
        vec![Ok(u32::MAX), Err("text".into())]
    );
}
