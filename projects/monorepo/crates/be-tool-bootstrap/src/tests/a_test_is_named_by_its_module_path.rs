use super::*;

#[test]
fn a_test_is_named_by_its_module_path() {
    let crate_of = |file, function, name| crate_of_function(file, function, name);
    assert_eq!(
        crate_of(
            "projects/be3/crates/be-host/src/media/tests/plays.rs",
            "plays",
            "media::tests::plays::plays"
        ),
        Some("projects/be3/crates/be-host".to_owned())
    );
    assert_eq!(
        crate_of("projects/be3/crates/beui/src/lib.rs", "lays_out", "lays"),
        Some("projects/be3/crates/beui".to_owned())
    );
    assert_eq!(
        crate_of(
            "projects/be3/crates/beui/src/text/mod.rs",
            "wraps",
            "text::wraps"
        ),
        Some("projects/be3/crates/beui".to_owned())
    );
    assert_eq!(
        crate_of(
            "projects/be3/crates/beui/src/bin/tool/main.rs",
            "runs",
            "main::runs"
        ),
        None
    );
    assert_eq!(
        crate_of("projects/be3/crates/beui/tests/layout.rs", "fits", "fits"),
        Some("projects/be3/crates/beui".to_owned())
    );
    assert_eq!(
        crate_of(
            "projects/be3/crates/beui/tests/layout.rs",
            "fits",
            "layout::fits"
        ),
        None
    );
    assert_eq!(
        crate_of("projects/be3/crates/beui/build.rs", "fits", "fits"),
        None
    );
}
