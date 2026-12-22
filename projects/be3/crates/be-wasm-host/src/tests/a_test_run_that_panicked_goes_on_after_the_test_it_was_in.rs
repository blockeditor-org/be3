use crate::harness::last_started;

/// A panic ends a wasm test run in the middle of a line, which names the test it was in: the
/// tests after that one are what is left, whatever the tests before it printed.
#[test]
fn a_test_run_that_panicked_goes_on_after_the_test_it_was_in() {
    let names = ["tests::a", "tests::a_b", "tests::c"].map(str::to_owned);
    let ran = "\nrunning 3 tests\ntest tests::a ... a test printed: test tests::c ... \nok\n";
    assert_eq!(last_started(&names, ran), Some(0));
    assert_eq!(
        last_started(&names, &format!("{ran}test tests::a_b ... ")),
        Some(1)
    );
    assert_eq!(last_started(&names, "\nrunning 3 tests\n"), None);
}
