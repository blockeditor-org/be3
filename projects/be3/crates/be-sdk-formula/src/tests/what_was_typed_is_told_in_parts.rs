use super::*;
use crate::{SpanKind, closed, mentioned};

#[test]
fn what_was_typed_is_told_in_parts() {
    let sheets = Sheets::sample();
    let parts = |text: &str| {
        let typed = sheets.book.read(COSTS, text);
        let spans = typed.spans.into_iter();
        let spans = spans.map(|span| match span.kind {
            SpanKind::Reference(_) => text[span.at].to_owned(),
            _ => format!("?{}", &text[span.at]),
        });
        spans.collect::<Vec<String>>().join(" ")
    };
    assert_eq!(parts("Each * Seats + nothing"), "Each Seats ?nothing");
    assert_eq!(
        parts("IF(Keep, [Budget].Budget, WHAT(B2:B3))"),
        "Keep [Budget].Budget ?WHAT B2:B3"
    );

    let is_many = |text: &str| sheets.book.read(COSTS, text).is_many;
    assert!(is_many("SUM("));
    assert!(is_many("SUM(Each, IF(Keep, "));
    assert!(!is_many("SUMIF(Category, "));
    assert!(!is_many("SUM(Each) + "));

    assert_eq!(closed("SUM(Each, (1 + 2"), "SUM(Each, (1 + 2))");
    assert_eq!(closed("\"(\" & Item)"), "\"(\" & Item)");
    assert_eq!(
        mentioned("SUM(Budget.Left) + [My costs].Each + budget.A1 + Other."),
        ["Budget", "My costs", "Other"]
    );
}
