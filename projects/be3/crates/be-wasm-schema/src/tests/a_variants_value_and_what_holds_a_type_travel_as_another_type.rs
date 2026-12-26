use super::*;

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Edit {
    /// A range of pointer-sized numbers, written as two u64s.
    Select(#[schema(with = (u64, u64))] std::ops::Range<usize>),
    Caret {
        #[schema(with = Option<u64>)]
        at: Option<usize>,
        #[schema(with = Vec<u32>)]
        marks: Vec<usize>,
    },
}

/// A tuple variant's value, and an `Option`, a `Vec` or a range of a type written as another,
/// travel as that other type, read back as they were.
#[test]
fn a_variants_value_and_what_holds_a_type_travel_as_another_type() {
    for edit in [
        Edit::Select(3..9),
        Edit::Caret {
            at: Some(4),
            marks: vec![1, 2],
        },
        Edit::Caret {
            at: None,
            marks: Vec::new(),
        },
    ] {
        assert_eq!(decode::<Edit>(&bytes(&edit)), Ok(edit));
    }
    assert_eq!(
        bytes(&Edit::Select(3..9)),
        bytes(&EditWire::Select((3, 9))),
        "the range is its start and end"
    );
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum EditWire {
    Select((u64, u64)),
}
