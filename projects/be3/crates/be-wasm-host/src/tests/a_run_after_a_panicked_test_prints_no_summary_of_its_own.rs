use crate::harness::SUMMARY;
use crate::wasi::LinesWithout;

#[test]
fn a_run_after_a_panicked_test_prints_no_summary_of_its_own() {
    // The harness writes a line in pieces, its summary's first words apart from the rest.
    let printed = |pieces: &[&str]| {
        let mut lines = LinesWithout::new(SUMMARY);
        let mut printed = Vec::new();
        for piece in pieces {
            printed.extend(lines.write(piece.as_bytes()));
        }
        printed.extend(lines.finish());
        String::from_utf8(printed).expect("still text")
    };
    let tests = [
        "test tests::a",
        " ... ",
        "ok",
        "\ntest tests::b ... a test result: 3\nok\n",
    ];
    let summary = ["\ntest ", "result: ", "ok", ". 2 passed; 0 failed\n", "\n"];
    assert_eq!(
        printed(&[&tests[..], &summary].concat()),
        format!("{}\n\n", tests.concat())
    );
    assert_eq!(printed(&["test tests::c", " ... "]), "test tests::c ... ");
}
