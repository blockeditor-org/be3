use super::*;

#[test]
fn what_named_nothing_stays_a_word() {
    use crate::SpanKind;
    let mut sheets = Sheets::sample();
    sheets.put(at(SCRATCH, 0, 0), "=Later + C");
    let unknown = Value::Error(Error::Name("Later".to_owned()));
    assert_eq!(sheets.value(at(SCRATCH, 0, 0)), unknown);
    let Cell::Formula(formula) = &sheets.tables[&SCRATCH].rows[0].cells[&column_id(SCRATCH, 0)]
    else {
        panic!("no formula");
    };
    let formula = formula.clone();
    sheets.change(SCRATCH, |table| table.columns[1].name = "Later".to_owned());
    assert_eq!(sheets.value(at(SCRATCH, 0, 0)), unknown);
    let shown = sheets.book.show(SCRATCH, &formula);
    let spans: Vec<_> = shown
        .spans
        .iter()
        .map(|span| (&shown.text[span.at.clone()], span.kind))
        .collect();
    assert_eq!(
        spans,
        [("Later", SpanKind::Unknown), ("C", SpanKind::Reference(1))],
    );
    // A build that lacks the function can't say what another makes of the rest.
    assert_eq!(
        sheets.result(at(SCRATCH, 0, 0), "IFERROR(NEWER(1), 2)"),
        Value::Error(Error::Name("NEWER".to_owned())),
    );
    // Nor can one that reads it in another cell.
    for (text, error) in [
        ("NEWER(1)", Error::Name("NEWER".to_owned())),
        ("Nothing", Error::Name("Nothing".to_owned())),
        ("1 ! 2", Error::Syntax),
        ("1 +", Error::Incomplete),
    ] {
        sheets.put(at(SCRATCH, 0, 0), &format!("={text}"));
        let caught = sheets.result(at(SCRATCH, 0, 1), "IFERROR(A1, 2)");
        assert_eq!(caught, Value::Error(error));
    }
    sheets.put(at(SCRATCH, 0, 0), "=1 / 0");
    assert_eq!(sheets.value(at(SCRATCH, 0, 1)), Value::Number(2.0));
}
