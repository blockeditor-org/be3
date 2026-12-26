use super::{options, run_ok, scratch, shell};

#[test]
fn snapshots_names_the_made_directory() {
    let directory = scratch("snapshots");
    let out = directory.join("snapshots");
    let mut options = options(shell("touch \"$MADE_SNAPSHOTS/a.snap\""));
    options.snapshots = Some(out.clone());
    assert_eq!(run_ok(&options), 0);
    assert!(out.join("a.snap").is_file());
}
