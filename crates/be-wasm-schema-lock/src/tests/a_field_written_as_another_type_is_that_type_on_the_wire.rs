use super::*;

#[test]
fn a_field_written_as_another_type_is_that_type_on_the_wire() {
    // Its own type does not travel, so a pointer-sized one is allowed.
    let source = "#[derive(Schema)] #[schema(unfrozen)]
        struct Page { #[schema(with = u32)] offset: usize }";
    let lock = lock_of(&[("a.rs", source)], &Lock::default()).unwrap();
    assert_eq!(ids(&lock, "Page"), [(1, "offset".into(), false)]);
    // Its default is that type's.
    let defaulted = "#[derive(Schema)] #[schema(unfrozen)]
        struct Page { #[schema(with = u32, default = 3)] offset: usize }";
    one_error(
        lock_of(&[("a.rs", defaulted)], &Lock::default()),
        "takes its default from that type",
    );
}
