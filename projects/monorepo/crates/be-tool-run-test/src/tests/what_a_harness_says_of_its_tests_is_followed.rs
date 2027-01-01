use crate::progress::Progress;

/// What is said of a harness stopped after writing `output`, however it was cut into reads.
fn stopped(output: &str) -> String {
    let mut whole = Progress::default();
    whole.read(output.as_bytes());
    let mut bytes = Progress::default();
    for byte in output.as_bytes() {
        bytes.read(&[*byte]);
    }
    assert_eq!(whole, bytes);
    whole.stopped("5m")
}

#[test]
fn what_a_harness_says_of_its_tests_is_followed() {
    let running = |names: &str| {
        format!("no test ended for 5m, so the run was stopped; still running: {names}")
    };
    let last = |name: &str| {
        format!("no test ended for 5m, so the run was stopped; the last to end was {name}")
    };
    assert_eq!(
        stopped("no harness's output\nok\n"),
        "the test ran for over 5m and was stopped"
    );
    // Several at once.
    let several = "\nrunning 4 tests\ntest a::one ... ok\ntest two - should panic ... FAILED\n";
    assert_eq!(stopped(several), last("two"));
    let slow = format!(
        "{several}test three has been running for over 60 seconds\ntest four has been running for over 60 seconds\n"
    );
    assert_eq!(stopped(&slow), running("three, four"));
    assert_eq!(
        stopped(&format!("{slow}test three - should panic ... ok\n")),
        running("four")
    );
    // One after another, with what a test writes itself.
    let after = "running 2 tests\ntest one ... said\n";
    assert_eq!(stopped(after), running("one"));
    assert_eq!(stopped(&format!("{after}ok\n")), last("one"));
    assert_eq!(
        stopped(&format!("{after}more, and ok\ntest two ... ")),
        running("two")
    );

    let mut progress = Progress::default();
    assert!(!progress.read(b"\nrunning 1 test\ntest o"));
    assert!(progress.ran_one);
    assert!(progress.read(b"ne ... "));
    assert!(!progress.read(b"said\n"));
    assert!(progress.read(b"ok\n"));
    assert!(!progress.read(b"\ntest result: ok. 1 passed\n"));
}
