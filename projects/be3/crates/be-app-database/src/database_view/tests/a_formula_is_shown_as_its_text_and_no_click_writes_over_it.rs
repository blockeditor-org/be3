use be_type_database::formula::{Formula, FormulaPiece, ReferredColumn, ReferredRows};

use super::*;

/// Nothing works out a formula yet, so it is shown as what it is, whatever its field holds. A
/// cell's own is cleared with a button; its field's is not the cell's to clear.
#[test]
fn a_formula_is_shown_as_its_text_and_no_click_writes_over_it() {
    let mut fixture = viewed(&[
        ("Name", DatabaseFieldType::String),
        ("Price", DatabaseFieldType::Number),
        ("Paid", DatabaseFieldType::Boolean),
        ("State", DatabaseFieldType::Enum),
    ]);
    let [name, price, paid, state] = [0, 1, 2, 3].map(|at| fixture.fields[at]);
    let formula = |rows, before: &str, after: &str| {
        let column = ReferredColumn {
            table: None,
            field: price,
            rows,
        };
        let pieces = vec![
            FormulaPiece::Text(before.into()),
            FormulaPiece::Column(column),
            FormulaPiece::Text(after.into()),
        ];
        Formula {
            pieces,
            ..Formula::default()
        }
    };
    let large = formula(ReferredRows::This, "", ">100");
    fixture.set(0, name, DatabaseValue::String("Tent".into()));
    fixture.set(0, price, DatabaseValue::Number(120.0));
    fixture.set(0, paid, CellValue::Formula(large.clone()));
    fixture.set(0, state, CellValue::Formula(large));
    fixture.set(1, name, DatabaseValue::String("All".into()));
    let total = formula(ReferredRows::All, "SUM(", ")*1.2");
    fixture.set(1, price, CellValue::Formula(total));
    let every = formula(ReferredRows::This, "", "=0");
    let every = SchemaField::FORMULA.set(ObjectId::from_uuid(paid), &Some(every));
    fixture.edit(&every.into());
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Spreadsheet,
    ));
    fixture.settle();
    let before = fixture.database();

    for row in [0, 1] {
        fixture
            .harness
            .click(format!("database-view.cell.{row}.{paid}"));
        fixture.settle();
    }
    assert_eq!(fixture.database(), before, "a click ticks no formula");
    fixture
        .harness
        .snapshot("a_formula_is_shown_as_its_text_and_no_click_writes_over_it");

    let clear = |field: Uuid| format!("database-view.cell-editor.field.{field}.clear");
    assert!(!fixture.harness.shown(&clear(paid)), "it is the field's");
    fixture
        .harness
        .click(format!("database-view.cell.0.{paid}"));
    fixture.settle();
    fixture.harness.click(clear(paid));
    fixture.settle();
    assert!(fixture.database().rows[0].values.get(&paid).is_none());

    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.settle();
    let line = format!("database-view.list.row.{}", fixture.row(0).as_uuid());
    fixture.harness.click(line);
    fixture.settle();
    fixture
        .harness
        .snapshot("a_row_shows_its_formulas_in_its_pane");
}
