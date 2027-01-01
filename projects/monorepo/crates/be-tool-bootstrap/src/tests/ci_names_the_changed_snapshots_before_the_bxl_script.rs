use super::*;

#[test]
fn ci_names_the_changed_snapshots_before_the_bxl_script() {
    let events = Path::new("target/events");
    let again = [
        "crates/a/snapshots/one.snap".to_owned(),
        "crates/b/snapshots/two.snap".to_owned(),
    ];
    assert_eq!(
        crate::verify::again_config(&again),
        "[monorepo]\nagain = crates/a/snapshots/one.snap,crates/b/snapshots/two.snap\n"
    );
    let named = Some(Path::new("target/again.buckconfig"));
    assert_eq!(
        crate::verify::bxl_arguments("linux_x86_64", &["snapshot-tests"], events, named),
        [
            "bxl",
            "--keep-going",
            "--event-log",
            "target/events",
            "--config-file",
            "target/again.buckconfig",
            "//projects/monorepo/buck/dev/verify.bxl:main",
            "--",
            "--host",
            "linux_x86_64",
            "--part",
            "snapshot-tests",
        ]
    );
    assert!(
        !crate::verify::bxl_arguments("linux_x86_64", &[], events, None)
            .iter()
            .any(|argument| argument == "--config-file")
    );
}
