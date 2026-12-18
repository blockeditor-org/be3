use super::*;

#[test]
fn a_field_written_as_another_type_is_that_type_on_the_wire() {
    // Its own type does not travel, so a pointer-sized one is allowed.
    let source = "#[derive(Schema)] #[schema(unfrozen)]
        struct Page { #[schema(with = u32)] offset: usize }";
    let lock = lock_of(&[("a.rs", source)], &Lock::default()).unwrap();
    assert_eq!(ids(&lock, "Page"), [(1, "offset".into(), false)]);
    // That type may be generic, and words after it are still read.
    let generic = "#[derive(Schema)] #[schema(unfrozen)]
        struct Page { #[schema(with = Places<Vec<(u64, Level)>>, critical)] offsets: Vec<(usize, Level)> }";
    let lock = lock_of(&[("a.rs", generic)], &Lock::default()).unwrap();
    assert_eq!(ids(&lock, "Page"), [(1, "offsets".into(), false)]);
    let field: syn::Field = syn::parse_quote! {
        #[schema(with = Places<Vec<(u64, Level)>>, critical)] offsets: Vec<(usize, Level)>
    };
    assert!(schema_with(&field.attrs).is_some());
    assert!(has_schema_word(&field.attrs, "critical"));
    // Its default is that type's.
    let defaulted = "#[derive(Schema)] #[schema(unfrozen)]
        struct Page { #[schema(with = u32, default = 3)] offset: usize }";
    one_error(
        lock_of(&[("a.rs", defaulted)], &Lock::default()),
        "takes its default from that type",
    );
}
