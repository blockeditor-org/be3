use crate::test_names::module_of;

#[test]
fn a_test_is_named_by_its_module_path() {
    assert_eq!(
        module_of("projects/be3/crates/be-host/src/media/tests/plays.rs").as_deref(),
        Some("media::tests::plays")
    );
    assert_eq!(
        module_of("projects/be3/crates/beui/src/lib.rs").as_deref(),
        Some("")
    );
    assert_eq!(
        module_of("crates/beui/src/text/mod.rs").as_deref(),
        Some("text")
    );
    assert_eq!(
        module_of("projects/be3/crates/beui/src/bin/tool/main.rs"),
        None
    );
    assert_eq!(module_of("projects/be3/crates/beui/src/main.rs"), None);
    assert_eq!(module_of("projects/be3/crates/beui/build.rs"), None);
    assert_eq!(module_of("projects/be3/crates/resrc/lib.rs"), None);
}
