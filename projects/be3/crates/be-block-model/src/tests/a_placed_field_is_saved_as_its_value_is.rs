use super::*;

#[test]
fn a_placed_field_is_saved_as_its_value_is() {
    #[derive(Clone, Debug, Default, Model, PartialEq)]
    #[schema(unfrozen)]
    struct Loose {
        name: String,
        at: i32,
        inside: List<Loose>,
    }
    let (plane, _) = plane();

    let loose = Document::<Loose>::from_bytes(&plane.to_bytes()).expect("it decodes");

    let at: Vec<i32> = loose.root().inside.iter().map(|thing| thing.at).collect();
    assert_eq!(at, [100, 200, 5]);
    assert_eq!(loose.to_bytes(), plane.to_bytes());
}
