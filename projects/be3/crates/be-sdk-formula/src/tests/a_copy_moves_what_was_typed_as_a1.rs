use super::*;

#[test]
fn a_copy_moves_what_was_typed_as_a1() {
    let sheets = Sheets::sample();
    for (typed, columns, rows, copied) in [
        ("A1 + B2B", 1, 1, "B2 + B2B"),
        ("$A1 + A$1 + $A$1", 1, 1, "$A2 + B$1 + $A$1"),
        ("SUM(A$1:A1)", 0, 2, "SUM(A$1:A3)"),
        ("SUM(A:A, $A:$A, C)", 1, 0, "SUM(B:B,$A:$A, C)"),
        (
            "Budget.A1 + Assumptions.People",
            1,
            1,
            "Budget.B2 + Assumptions.People",
        ),
        ("A1 + 1", 0, -1, "#REF + 1"),
        ("A1:C1", 1, 0, "#REF"),
    ] {
        let formula = sheets.read(SCRATCH, typed);
        let copy = sheets.book.copied(SCRATCH, &formula, columns, rows);
        let shown = sheets.book.show(SCRATCH, &copy).text;
        assert_eq!(
            shown.replace(", ", ","),
            copied.replace(", ", ","),
            "{typed}"
        );
    }
}
