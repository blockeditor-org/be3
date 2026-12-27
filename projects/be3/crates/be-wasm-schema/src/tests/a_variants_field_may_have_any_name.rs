use super::*;

/// Named as the derive's own code names what it holds.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Named {
    Size {
        w: u32,
        key: u32,
        value: String,
        reader: bool,
    },
}

#[test]
fn a_variants_field_may_have_any_name() {
    let named = Named::Size {
        w: 1,
        key: 2,
        value: "a".into(),
        reader: true,
    };
    assert_eq!(decode::<Named>(&bytes(&named)), Ok(named));
}
