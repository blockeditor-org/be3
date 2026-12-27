use crate::{Definition, Describer, Descriptor, Member, Shape};

/// A descriptor of a type whose two variants are declared in this order.
fn declared(variants: [Member; 2]) -> String {
    let mut describer = Describer::default();
    let root = describer.define("Direction".to_owned(), |_| Definition::Enum {
        growth: crate::Growth::Never,
        variants: variants.into(),
    });
    let definitions = describer.definitions;
    Descriptor { root, definitions }.to_string()
}

/// Members are encoded by their ids, so moving one in the source changes no byte, and its type's
/// descriptor, which names the format, stays what it was.
#[test]
fn a_descriptor_says_nothing_of_the_order_members_are_declared_in() {
    let up = || Member::new(1, "Up", Shape::Unit);
    let down = || Member::new(2, "Down", Shape::Unit);
    assert_eq!(declared([up(), down()]), declared([down(), up()]));
}
