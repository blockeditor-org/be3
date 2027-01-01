use std::time::{Duration, Instant};

use super::{options, run_ok, shell};

#[test]
fn a_suite_may_take_longer_than_the_limit_while_its_tests_end() {
    let limit = Duration::from_secs(4);
    let mut options = options(shell(
        "for test in 1 2 3 4 5 6; do sleep 0.8; echo \"test number_$test ... ok\"; done",
    ));
    options.time_limit = Some(("4s".to_owned(), limit));
    let started = Instant::now();
    assert_eq!(run_ok(&options), 0);
    assert!(started.elapsed() > limit);
}
