use super::*;

#[test]
fn a_type_describes_its_bytes() {
    let descriptor = Descriptor::of::<Everything>();
    let path = "be_wasm_schema::tests::Everything";
    assert_eq!(descriptor.root, Shape::Named(path.into()));
    let Definition::Struct {
        fields,
        keeps_unknown,
    } = &descriptor.definitions[path]
    else {
        panic!("a struct");
    };
    assert!(!keeps_unknown);
    let shape = |name: &str| {
        let field = fields.iter().find(|field| field.name == name).unwrap();
        field.shape.as_ref().unwrap().to_string()
    };
    // As its bytes are, whatever spells the type: an Arc is what it holds, a byte vector a list
    // of u8, a BTreeMap and a HashMap both maps.
    for (name, shown) in [
        ("flag", "bool"),
        ("key", "[u8; 4]"),
        ("chunks", "[[u8]]"),
        ("names", "map<text, [u8]>"),
        ("counts", "map<text, u32>"),
        ("seen", "set<u16>"),
        ("triple", "(bool, i16, option<u8>)"),
        ("pairs", "be_wasm_schema::tests::Pair<text>"),
        ("shared", "text"),
        ("boxed", "be_wasm_schema::tests::PersonV1"),
        ("nonzero", "nonzero<u32>"),
        ("waited", "duration"),
        ("id", "be_wasm_schema::tests::Id"),
    ] {
        assert_eq!(shape(name), shown, "{name}");
    }
    assert_eq!(
        descriptor.definitions["be_wasm_schema::tests::Id"],
        Definition::Newtype(Shape::U64)
    );
    // Every named type it holds is defined, a struct variant under its enum.
    assert!(
        descriptor
            .definitions
            .contains_key("be_wasm_schema::tests::ShapeV2#Square")
    );
    // A newtype's bytes are its field's.
    let id = Shape::Named("be_wasm_schema::tests::Id".into());
    assert_eq!(descriptor.resolve(&id), &Shape::U64);
    assert_eq!(descriptor.wire(&id), Wire::Fixed64);
}
