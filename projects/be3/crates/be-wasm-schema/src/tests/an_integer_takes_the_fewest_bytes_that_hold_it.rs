use super::*;

/// `value` is written as `wire` says, alone and as a variant's value, and reads back; every
/// wider width up to its type's reads as it too, but is not canonical, and one past that is
/// refused.
fn takes<T>(value: T, wire: Wire, wider: &[Vec<u8>])
where
    T: Encode + for<'de> Decode<'de> + PartialEq + std::fmt::Debug + Copy,
{
    let encoded = bytes(&value);
    assert_eq!(encoded[0], 0x10 | wire as u8, "{value:?}");
    assert_eq!(encoded.len(), 1 + wire.fixed_size().unwrap(), "{value:?}");
    assert_eq!(encoded_len(&value), Ok(encoded.len()));
    assert_eq!(decode_canonical::<T>(&encoded), Ok(value));
    assert_eq!(
        decode_canonical::<Option<T>>(&bytes(&Some(value))),
        Ok(Some(value))
    );
    for bytes in wider {
        let wire = match bytes.len() {
            2 => Wire::Fixed16,
            4 => Wire::Fixed32,
            8 => Wire::Fixed64,
            _ => Wire::Fixed128,
        };
        let long = outermost(wire, bytes);
        if bytes.len() > size_of::<T>() {
            assert!(matches!(kind(decode::<T>(&long)), ErrorKind::Wire { .. }));
            continue;
        }
        assert_eq!(decode::<T>(&long), Ok(value));
        assert_eq!(kind(decode_canonical::<T>(&long)), ErrorKind::NotCanonical);
    }
}

#[test]
fn an_integer_takes_the_fewest_bytes_that_hold_it() {
    use Wire::{Fixed8, Fixed16, Fixed32, Fixed64, Fixed128};
    let sizes = [2, 4, 8, 16];
    let unsigned = |value: u128, wire: Wire| {
        let wider: Vec<_> = sizes
            .into_iter()
            .filter(|size| *size > wire.fixed_size().unwrap())
            .map(|size| value.to_le_bytes()[..size].to_vec())
            .collect();
        takes(value, wire, &wider);
        if let Ok(value) = u64::try_from(value) {
            takes(value, wire, &wider);
        }
    };
    unsigned(0, Fixed8);
    unsigned(u8::MAX.into(), Fixed8);
    unsigned(u128::from(u8::MAX) + 1, Fixed16);
    unsigned(u16::MAX.into(), Fixed16);
    unsigned(u128::from(u16::MAX) + 1, Fixed32);
    unsigned(u32::MAX.into(), Fixed32);
    unsigned(u128::from(u32::MAX) + 1, Fixed64);
    unsigned(u64::MAX.into(), Fixed64);
    unsigned(u128::from(u64::MAX) + 1, Fixed128);
    unsigned(u128::MAX, Fixed128);

    // A signed one is widened by its sign bit, so each width holds what its own type does.
    let signed = |value: i128, wire: Wire| {
        let wider: Vec<_> = sizes
            .into_iter()
            .filter(|size| *size > wire.fixed_size().unwrap())
            .map(|size| value.to_le_bytes()[..size].to_vec())
            .collect();
        takes(value, wire, &wider);
        if let Ok(value) = i64::try_from(value) {
            takes(value, wire, &wider);
        }
    };
    for value in [0, -1, i8::MIN.into(), i8::MAX.into()] {
        signed(value, Fixed8);
    }
    for (least, most, wire) in [
        (i16::MIN.into(), i16::MAX.into(), Fixed16),
        (i32::MIN.into(), i32::MAX.into(), Fixed32),
        (i64::MIN.into(), i64::MAX.into(), Fixed64),
        (i128::MIN, i128::MAX, Fixed128),
    ] {
        signed(least, wire);
        signed(most, wire);
    }
    signed(i128::from(i8::MIN) - 1, Fixed16);
    signed(i128::from(i8::MAX) + 1, Fixed16);
    signed(i128::from(i16::MIN) - 1, Fixed32);
    signed(i128::from(i16::MAX) + 1, Fixed32);
    signed(i128::from(i32::MIN) - 1, Fixed64);
    signed(i128::from(i32::MAX) + 1, Fixed64);
    signed(i128::from(i64::MIN) - 1, Fixed128);
    signed(i128::from(i64::MAX) + 1, Fixed128);

    // Floats keep their type's width.
    takes(1.0f32, Fixed32, &[]);
    takes(0.0f64, Fixed64, &[]);
}
