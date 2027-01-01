use super::*;

#[test]
fn a_choice_is_what_it_is_called_now() {
    let mut sheets = Sheets::sample();
    let software = Uuid::from_u128(7);
    sheets.change(COSTS, |table| {
        let options = [(software, "Software"), (Uuid::from_u128(8), "Office")];
        let options = options.map(|(id, name)| (id, name.to_owned()));
        table.columns[1].options = options.to_vec();
    });
    let choice = Value::Named {
        id: software,
        name: "Software".to_owned(),
    };
    sheets.put_cell(at(COSTS, 1, 0), Some(Cell::Value(choice)));
    let formula = sheets.read(COSTS, "Category = Category.software");
    sheets.put_cell(at(COSTS, 6, 0), Some(Cell::Formula(formula.clone())));
    assert_eq!(sheets.told(at(COSTS, 6, 0)), "TRUE");
    assert_eq!(
        sheets.result(at(COSTS, 6, 1), "Category = \"SOFTWARE\""),
        Value::Bool(true),
    );
    let other = sheets.shown(SCRATCH, "[Monthly costs].Category.Software");
    assert_eq!(other, "[Monthly costs].Category.Software");
    sheets.change(COSTS, |table| {
        table.columns[1].options[0].1 = "Our tools".to_owned()
    });
    assert_eq!(
        sheets.book.show(COSTS, &formula).text,
        "Category = Category.[Our tools]"
    );
    sheets.change(COSTS, |table| drop(table.columns[1].options.remove(0)));
    assert_eq!(
        sheets.value(at(COSTS, 6, 0)),
        Value::Error(Error::Gone(Gone::Choice)),
    );
}
