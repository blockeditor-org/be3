use super::*;

#[test]
fn ci_names_the_changed_snapshots_before_the_bxl_script() {
    let events = Path::new("target/events");
    let again = [
        "crates/a/snapshots/one.snap".to_owned(),
        "crates/b/snapshots/two.snap".to_owned(),
    ];
    assert_eq!(
        crate::verify::bxl_arguments("linux_x86_64", &["snapshot-tests"], events, &again),
        [
            "bxl",
            "--keep-going",
            "--event-log",
            "target/events",
            "-c",
            "monorepo.again=crates/a/snapshots/one.snap,crates/b/snapshots/two.snap",
            "//projects/monorepo/buck/dev/verify.bxl:main",
            "--",
            "--host",
            "linux_x86_64",
            "--part",
            "snapshot-tests",
        ]
    );
    assert!(
        !crate::verify::bxl_arguments("linux_x86_64", &[], events, &[])
            .iter()
            .any(|argument| argument == "-c")
    );
}
