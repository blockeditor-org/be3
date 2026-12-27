use super::*;
use crate::Shape;

/// An edit names a field by its place in the source, so a journal is replayed only by a build
/// that counts them alike: two fields that trade places are another schema, though their ids,
/// and so the content's descriptor, are the same, and so are two of an object in a list.
#[test]
fn a_session_schema_tells_the_order_of_every_kinds_fields() {
    let places = Outline::kind().places();
    assert!(Document::<Outline>::session_schema().ends_with(&places));

    let mut swapped = Outline::kind();
    swapped.properties.swap(0, 1);
    assert_ne!(swapped.places(), places);

    let mut within = Outline::kind();
    for property in &mut within.properties {
        if let Shape::List(item) = &mut property.shape {
            *item = || {
                let mut item = Corner::kind();
                item.properties.swap(0, 1);
                item
            };
        }
    }
    assert_ne!(within.places(), places);
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Outline {
    name: String,
    closed: bool,
    corners: List<Corner>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Corner {
    x: u32,
    y: u32,
}
