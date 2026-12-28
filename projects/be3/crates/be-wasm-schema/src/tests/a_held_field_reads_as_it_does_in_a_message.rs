use super::*;

#[test]
fn a_held_field_reads_as_it_does_in_a_message() {
    let fields = |fields: &[(Key, &dyn Fn(Key, &mut Writer))]| {
        let mut w = Writer::new();
        for (key, write) in fields {
            write(*key, &mut w);
        }
        w.into_bytes()
    };
    let one = Key::new(1);
    // An integer is written in the fewest bytes that hold it: four, and one.
    let wide = |key: Key, w: &mut Writer| w.field(key, &70_000u32).unwrap();
    let narrow = |key: Key, w: &mut Writer| w.field(key, &7u32).unwrap();

    assert_eq!(decode_held::<u32>(&[]), Ok(0));
    assert_eq!(decode_held::<Option<u32>>(&[]), Ok(None));
    assert_eq!(
        kind(decode_held::<std::num::NonZeroU32>(&[])),
        ErrorKind::Missing
    );
    assert_eq!(decode_held::<u32>(&fields(&[(one, &wide)])), Ok(70_000));
    assert_eq!(decode_held::<u32>(&fields(&[(one, &narrow)])), Ok(7));
    assert_eq!(
        kind(decode_held::<u16>(&fields(&[(one, &wide)]))),
        ErrorKind::Wire {
            expected: Wire::Fixed16,
            found: Wire::Fixed32
        }
    );

    // A later build's field is skipped, on either side of it, unless a reader must understand it.
    let (newer, needed) = (Key::new(2), Key::flagged(2, true, false));
    assert_eq!(
        decode_held::<u32>(&fields(&[(one, &wide), (newer, &narrow)])),
        Ok(70_000)
    );
    assert_eq!(
        decode_held::<u32>(&fields(&[(newer, &narrow), (one, &wide)])),
        Ok(70_000)
    );
    assert_eq!(decode_held::<u32>(&fields(&[(newer, &narrow)])), Ok(0));
    assert_eq!(
        kind(decode_held::<u32>(&fields(&[
            (one, &wide),
            (needed, &narrow)
        ]))),
        ErrorKind::NotUnderstood(2)
    );
    assert_eq!(
        kind(decode_held::<u32>(&fields(&[(one, &wide), (one, &wide)]))),
        ErrorKind::Repeated(1)
    );
    // Bytes this build did not write (it writes one NaN) may hold a NaN with a payload, whose bits
    // both keep.
    let bits = 0xffc1_2345u32;
    let single = fields(&[(one, &|key, w| {
        w.raw_field(key, Wire::Fixed32, &bits.to_le_bytes())
    })]);
    assert_eq!(decode_held::<f32>(&single).unwrap().to_bits(), bits);
    assert_eq!(decode::<f32>(&single).unwrap().to_bits(), bits);
    let bits = 0x7ff8_0000_dead_beefu64;
    let double = fields(&[(one, &|key, w| {
        w.raw_field(key, Wire::Fixed64, &bits.to_le_bytes())
    })]);
    assert_eq!(decode_held::<f64>(&double).unwrap().to_bits(), bits);
    assert_eq!(decode::<f64>(&double).unwrap().to_bits(), bits);
    let whole = fields(&[(one, &wide)]);
    assert_eq!(kind(decode_held::<u32>(&whole[..4])), ErrorKind::Truncated);
}
