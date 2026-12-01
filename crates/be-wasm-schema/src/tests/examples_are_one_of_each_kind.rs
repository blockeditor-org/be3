use super::*;

#[test]
fn examples_are_one_of_each_kind() {
    let shapes = ShapeV2::examples(frozen::EXAMPLE_DEPTH);
    assert!(matches!(
        shapes[..],
        [ShapeV2::Dot, ShapeV2::Circle(_), ShapeV2::Square { .. }]
    ));
    let [person] = &PersonV2::examples(frozen::EXAMPLE_DEPTH)[..] else {
        panic!("one person");
    };
    assert_eq!(person.email.as_deref(), Some("text"));
    assert_eq!(person.tags, ["text"]);
    assert_eq!(person.age, u32::MAX);
    // Every example reads back as it was written.
    for example in Everything::examples(frozen::EXAMPLE_DEPTH) {
        assert_eq!(decode::<Everything>(&bytes(&example)), Ok(example));
    }
}
