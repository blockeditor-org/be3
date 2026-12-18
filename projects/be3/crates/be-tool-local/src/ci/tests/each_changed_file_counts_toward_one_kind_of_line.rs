use super::super::lines::{Kind, kind};

#[test]
fn each_changed_file_counts_toward_one_kind_of_line() {
    for (path, expected) in [
        ("projects/be3/crates/beui/src/layout.rs", Some(Kind::Rust)),
        ("projects/be3/crates/beui/src/tests.rs", Some(Kind::Tests)),
        (
            "projects/be3/crates/beui/src/tests/a_row_fits.rs",
            Some(Kind::Tests),
        ),
        (
            "projects/be3/crates/be-host-tests/src/lib.rs",
            Some(Kind::Tests),
        ),
        ("projects/be3/compile_fail/src/view.rs", Some(Kind::Tests)),
        (
            "projects/be3/crates/be-tool-local/src/ci.rs",
            Some(Kind::Build),
        ),
        (
            "projects/monorepo/crates/be-tool-verify/src/lib.rs",
            Some(Kind::Build),
        ),
        (
            "projects/be3/crates/be-tool-local/src/ci/tests.rs",
            Some(Kind::Tests),
        ),
        ("projects/be3/crates/beui/BUCK", Some(Kind::Build)),
        ("projects/be3/crates/beui/Cargo.toml", Some(Kind::Build)),
        ("projects/monorepo/buck/dev/test.bxl", Some(Kind::Build)),
        ("scripts/verify", Some(Kind::Build)),
        ("Cargo.lock", Some(Kind::Build)),
        ("projects/be3/guides/beui.md", Some(Kind::Markdown)),
        (
            "projects/be3/crates/be-tool-local/README.md",
            Some(Kind::Markdown),
        ),
        (
            "projects/be3/crates/be-host/web/index.js",
            Some(Kind::Other),
        ),
        (
            "projects/be3/crates/be-app-pdf/manifest.json",
            Some(Kind::Other),
        ),
        ("scriptsx/run", Some(Kind::Other)),
        (
            "projects/be3/crates/beui-demo/snapshots/buttons.paint",
            None,
        ),
        (
            "projects/be3/crates/be-app-checklist/snapshots/adding_an_item_puts_it_on_the_list.paint",
            None,
        ),
    ] {
        assert_eq!(kind(path), expected, "{path}");
    }
}
