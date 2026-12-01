use super::*;

#[test]
fn the_derive_refuses_a_frozen_member_removed() {
    let input: syn::DeriveInput =
        syn::parse_str("#[schema(frozen)] struct Person { name: String }").unwrap();
    let errors = numbered(&input, &frozen_person()).unwrap_err();
    assert!(
        errors[0].contains("Person.age is frozen and no longer in the source"),
        "{errors:?}"
    );
}
