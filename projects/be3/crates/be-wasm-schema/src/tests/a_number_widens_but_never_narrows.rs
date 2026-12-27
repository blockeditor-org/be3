use super::*;

#[test]
fn a_number_widens_but_never_narrows() {
    // Fields widened from u32 to u64, f32 to f64 and a list of i16 to i64 still read what was
    // written before.
    let narrow = Narrow {
        count: 5,
        ratio: 1.5,
        offsets: vec![-1, 2],
    };
    assert_eq!(
        decode::<Wide>(&bytes(&narrow)),
        Ok(Wide {
            count: 5,
            ratio: 1.5,
            offsets: vec![-1, 2]
        })
    );
    assert_eq!(decode::<Vec<u128>>(&bytes(&vec![7u32])), Ok(vec![7]));
    // An older build reading a widened field reads what fits and refuses the rest, rather than
    // misreading it.
    let wide = |count, ratio| {
        bytes(&Wide {
            count,
            ratio,
            offsets: Vec::new(),
        })
    };
    assert_eq!(
        decode::<Narrow>(&wide(u32::MAX.into(), 0.0)).map(|narrow| narrow.count),
        Ok(u32::MAX)
    );
    assert_eq!(
        kind(decode::<Narrow>(&wide(u64::from(u32::MAX) + 1, 0.0))),
        ErrorKind::Wire {
            expected: Wire::Fixed32,
            found: Wire::Fixed64
        }
    );
    assert_eq!(
        kind(decode::<Narrow>(&wide(5, 0.5))),
        ErrorKind::Wire {
            expected: Wire::Fixed32,
            found: Wire::Fixed64
        }
    );
}
