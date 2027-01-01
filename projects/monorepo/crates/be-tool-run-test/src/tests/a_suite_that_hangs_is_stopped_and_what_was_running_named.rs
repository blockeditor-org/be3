use std::time::Duration;

use super::{options, run_ok, scratch, shell};
use crate::TIMED_OUT;

#[test]
fn a_suite_that_hangs_is_stopped_and_what_was_running_named() {
    let directory = scratch("hangs");
    let out = directory.join("out");
    let mut options = options(shell(
        "printf 'test ends ... ok\\ntest hangs ... '; echo said >&2; sleep 600 & wait",
    ));
    options.time_limit = Some(("3s".to_owned(), Duration::from_secs(3)));
    options.record = Some(out.clone());
    assert_eq!(run_ok(&options), 0);
    assert_eq!(
        std::fs::read_to_string(out.join("status")).unwrap(),
        format!("{TIMED_OUT}\n")
    );
    let log = std::fs::read_to_string(out.join("log")).unwrap();
    assert!(
        log.starts_with("test ends ... ok\ntest hangs ... said\nrun-test: "),
        "{log}"
    );
    assert!(
        log.ends_with("no test ended for 3s, so the run was stopped; still running: hangs\n"),
        "{log}"
    );
}
