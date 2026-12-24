use crate::harness::SUMMARY;
use crate::wasi::without_lines;

#[test]
fn a_run_after_a_panicked_test_prints_no_summary_of_its_own() {
    let printed = |written: &str| {
        String::from_utf8(without_lines(written.as_bytes(), SUMMARY)).expect("still text")
    };
    let tests = "test tests::a ... ok\ntest tests::b ... a test result: 3\nok\n";
    assert_eq!(
        printed(&format!("{tests}\ntest result: ok. 2 passed; 0 failed\n\n")),
        format!("{tests}\n\n")
    );
    assert_eq!(printed("test tests::c ... "), "test tests::c ... ");
}
