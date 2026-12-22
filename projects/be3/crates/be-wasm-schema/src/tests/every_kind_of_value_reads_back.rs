use super::*;

#[test]
fn every_kind_of_value_reads_back() {
    let everything = everything();
    assert_eq!(decode::<Everything>(&bytes(&everything)), Ok(everything));
    let tree = chain(5);
    assert_eq!(decode::<Tree>(&bytes(&tree)), Ok(tree));
    assert_eq!(decode::<Id>(&bytes(&Id(300))), Ok(Id(300)));
    assert_eq!(
        decode::<Pair<u32>>(&bytes(&Pair {
            first: 1,
            second: 2
        })),
        Ok(Pair {
            first: 1,
            second: 2
        })
    );
    assert_eq!(
        kind(decode::<std::num::NonZeroU32>(&0u32.to_le_bytes())),
        ErrorKind::OutOfRange
    );
}
