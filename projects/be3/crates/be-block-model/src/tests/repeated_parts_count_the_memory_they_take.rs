use super::*;
use crate::parts::{most_repeated, read_within};

#[test]
fn repeated_parts_count_the_memory_they_take() {
    assert_eq!(
        most_repeated(0),
        64 << 20,
        "a small document may still repeat 64 MiB"
    );
    assert_eq!(
        most_repeated(10 << 20),
        160 << 20,
        "a large one 16 times its size"
    );

    let small = part(Wire::Bytes, &[7; 1000]);
    let stream = |times: usize| {
        let root = root_of(names(Wire::Bytes, &vec![small.as_slice(); times]));
        [root, small.clone()].concat()
    };

    assert!(read_within(&stream(4), 3000).is_ok());
    assert!(
        read_within(&stream(5), 3000).is_err(),
        "the first is stored; each after it is a copy"
    );
}
