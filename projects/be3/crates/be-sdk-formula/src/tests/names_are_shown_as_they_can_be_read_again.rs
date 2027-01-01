use super::*;

#[test]
fn names_are_shown_as_they_can_be_read_again() {
    let mut sheets = Sheets::sample();
    sheets.change(SCRATCH, |table| {
        table.columns[1].name = "C".to_owned();
        table.columns[2].name = "c".to_owned();
    });
    for (typed, shown) in [
        ("[a NAME]*2", "[A name]*2"),
        ("sum( [A name] ; 1E5 )", "SUM( [A name] , 1e5 )"),
        ("C", "C"),
        ("[C (2)]", "[c (2)]"),
        ("scratch.C", "C"),
        ("C:C", "C:C"),
        ("$c:$c", "$C:$C"),
        ("a1", "A1"),
        ("$a$1:b3", "$A$1:B3"),
        ("Budget.a1 × 2 − 1 ÷ 3", "Budget.A1 * 2 - 1 / 3"),
        ("Budget.A1:B2", "Budget.A1:B2"),
        ("Budget.[B2]", "Budget.[B2]"),
        ("Assumptions.People", "Assumptions.People"),
        ("Assumptions.[tax rate]", "Assumptions.[Tax rate]"),
        ("Assumptions.Value", "Assumptions.Value"),
        ("\"a \"\"b\"\" C\"&true", "\"a \"\"b\"\" C\"&TRUE"),
        ("nothing + later(2)", "nothing + LATER(2)"),
        ("C[A name]", "C [A name]"),
        ("1C", "1 C"),
    ] {
        let formula = sheets.read(SCRATCH, typed);
        let text = sheets.book.show(SCRATCH, &formula).text;
        assert_eq!(text, shown);
        assert_eq!(sheets.read(SCRATCH, &text), formula, "{typed}");
    }
}
