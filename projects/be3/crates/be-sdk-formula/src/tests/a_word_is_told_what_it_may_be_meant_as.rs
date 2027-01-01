use super::*;
use crate::SuggestionKind;

#[test]
fn a_word_is_told_what_it_may_be_meant_as() {
    let mut sheets = Sheets::sample();
    sheets.change(COSTS, |table| {
        table.columns[1].options = vec![(Uuid::from_u128(1), "Software".to_owned())];
    });
    let others = ["Sales".to_owned(), "budget".to_owned()];
    let mut asked = |typed: &str| {
        let found = sheets.book.suggested(COSTS, typed, typed.len(), &others);
        let names = found.names.into_iter().map(|held| {
            let about = match held.kind {
                SuggestionKind::Column => "column".to_owned(),
                SuggestionKind::Table => "table".to_owned(),
                SuggestionKind::Choice => "choice".to_owned(),
                SuggestionKind::Cell(place) => told(&sheets.book.value(place)),
                SuggestionKind::Function(function) => function.arguments().to_owned(),
            };
            format!("{} {about}", held.text)
        });
        format!(
            "{}: {}",
            &typed[found.at],
            names.collect::<Vec<_>>().join("; ")
        )
    };
    assert_eq!(
        asked("Each + s"),
        "s: Seats column; Scratch. table; Sales. table; SUM( numbers…; \
         SUMIF( where, is, sum"
    );
    assert_eq!(
        asked("SUM([Month"),
        "[Month: Monthly column; MONTH( date"
    );
    assert_eq!(asked("Budget.l"), "Budget.l: Budget.Left column");
    assert_eq!(
        asked("Assumptions."),
        "Assumptions.: Assumptions.People 6; Assumptions.[Day rate] 420; \
         Assumptions.[Tax rate] 0.21"
    );
    assert_eq!(
        asked("Category = Category.so"),
        "Category.so: Category.Software choice"
    );
    assert_eq!(asked("Seats"), "Seats: ");
    for nothing in ["", "12", "Each + ", "\"Se"] {
        assert_eq!(asked(nothing), ": ", "{nothing}");
    }
}
