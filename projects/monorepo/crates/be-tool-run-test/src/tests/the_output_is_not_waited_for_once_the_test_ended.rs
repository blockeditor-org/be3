use std::time::{Duration, Instant};

use super::{options, run_ok, scratch, shell};

#[test]
fn the_output_is_not_waited_for_once_the_test_ended() {
    let left = scratch("left-behind").join("left");
    // It leaves the test's group, and only the launcher's main stops what does, so it stands for
    // what cannot be stopped, holding the output open.
    let mut options = options(shell(&format!(
        "echo 'running 1 test'; setsid sh -c 'echo > {left}; exec sleep 60' & until [ -e {left} ]; do sleep 0.01; done",
        left = left.display()
    )));
    options.one_test = true;
    let started = Instant::now();
    assert_eq!(run_ok(&options), 0);
    assert!(started.elapsed() < Duration::from_secs(40));
}
