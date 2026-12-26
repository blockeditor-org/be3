use super::*;

#[test]
fn a_type_that_holds_itself_is_described_once() {
    let descriptor = Descriptor::of::<Tree>();
    assert_eq!(descriptor.definitions.len(), 1);
    let Definition::Struct { fields, .. } = &descriptor.definitions["be_wasm_schema::tests::Tree"]
    else {
        panic!("a struct");
    };
    assert_eq!(
        fields[1].shape,
        Some(Shape::List(Box::new(descriptor.root.clone())))
    );
    // And so are its examples, ending where lists end.
    assert!(!Tree::examples(frozen::EXAMPLE_DEPTH).is_empty());
    assert!(!crate::fuzz::FuzzShape::examples(frozen::EXAMPLE_DEPTH).is_empty());
}
