use crate::same_but_for_case;

#[test]
fn a_file_beside_a_directory_of_its_name_in_another_case_is_reported() {
    let files = [
        "BUCK.v2",
        "projects/a/BUCK",
        "projects/a/buck/defs.bzl",
        "projects/a/buck/plans.bzl",
        "projects/b/BUCK.v2",
        "projects/b/buck/defs.bzl",
    ];
    assert_eq!(
        same_but_for_case(files.into_iter()),
        [("projects/a/BUCK", "projects/a/buck")]
    );
}
