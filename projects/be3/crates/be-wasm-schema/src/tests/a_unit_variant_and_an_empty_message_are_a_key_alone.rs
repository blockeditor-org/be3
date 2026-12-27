use super::*;

#[test]
fn a_unit_variant_and_an_empty_message_are_a_key_alone() {
    // A unit variant is its key: (2 << 4) | Empty.
    assert_eq!(bytes(&ModeV2::On), outermost(Wire::Message, &[0x20]));
    // A message whose fields are all left out is written as nothing: field 1, Empty.
    let empty = Wrapper {
        inner: PersonV1 {
            name: String::new(),
            age: 0,
        },
    };
    let encoded = outermost(Wire::Message, &[0x10]);
    assert_eq!(bytes(&empty), encoded);
    assert_eq!(decode::<Wrapper>(&encoded), Ok(empty));
    // And a default variant as a field is left out entirely.
    let dot = Drawing {
        shape: ShapeV2::Dot,
    };
    assert_eq!(bytes(&dot), [0x10]);
    assert_eq!(decode::<Drawing>(&[0x10]), Ok(dot));
}
