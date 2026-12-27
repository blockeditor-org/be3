use super::*;

#[test]
fn a_list_of_numbers_is_their_memory() {
    let numbers: Vec<u16> = (0..500).map(|i| i * 131).collect();
    let encoded = bytes(&numbers);
    // A key and a length, the numbers' type, then their memory.
    assert_eq!(encoded[4], Number::U16 as u8);
    assert_eq!(encoded.len(), 5 + numbers.len() * 2);
    let wide: Vec<i64> = vec![-1, 0, i64::MAX, 3];
    let floats: Vec<f64> = vec![1.5, -0.0, f64::INFINITY];
    if cfg!(target_endian = "little") {
        assert_eq!(&encoded[5..], bytemuck::cast_slice::<u16, u8>(&numbers));
        assert_eq!(&bytes(&wide)[3..], bytemuck::cast_slice::<i64, u8>(&wide));
        assert_eq!(
            &bytes(&floats)[3..],
            bytemuck::cast_slice::<f64, u8>(&floats)
        );
    }
    assert_eq!(decode::<Vec<u16>>(&encoded), Ok(numbers));
    assert_eq!(decode::<Vec<i64>>(&bytes(&wide)), Ok(wide));
    assert_eq!(decode::<Vec<f64>>(&bytes(&floats)), Ok(floats));

    // A list of one number type read as another is refused, never read as garbage.
    assert_eq!(
        kind(decode::<Vec<u32>>(&bytes(&vec![1u64]))),
        ErrorKind::Number {
            expected: Number::U32,
            found: Number::U64
        }
    );

    // A list holding NaN still writes every NaN alike.
    let odd_nan = f32::from_bits(0x7fc0_0001);
    assert_eq!(bytes(&vec![1.0, odd_nan]), bytes(&vec![1.0, f32::NAN]));

    assert_eq!(
        decode::<Vec<bool>>(&bytes(&vec![true, false])),
        Ok(vec![true, false])
    );
    assert_eq!(
        kind(decode::<Vec<bool>>(&outermost(
            Wire::Packed,
            &[Number::Bool as u8, 1, 2]
        ))),
        ErrorKind::OutOfRange
    );
}
