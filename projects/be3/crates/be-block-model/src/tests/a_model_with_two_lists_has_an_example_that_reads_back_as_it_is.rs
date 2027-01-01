use be_wasm_schema::frozen::verdict;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Shelves {
    upper: List<Held>,
    lower: List<Held>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Held {
    title: String,
    boxes: List<Boxed>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Boxed {
    title: String,
}

/// So that it can be frozen: what a document holds has one id each.
#[test]
fn a_model_with_two_lists_has_an_example_that_reads_back_as_it_is() {
    let missing = verdict::<Shelves>(None).expect_err("it has no record");
    let (_, record) = missing.split_once("\n\n").expect("a record to add");
    assert_eq!(verdict::<Shelves>(Some(record)), Ok(()));
}
