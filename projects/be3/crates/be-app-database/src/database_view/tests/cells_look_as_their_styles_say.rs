use be_type_database::database::DatabaseRow;
use be_type_database::database_schema::ChoiceColor;
use be_type_database::database_view::{ColumnRef, ViewColumn};
use be_type_database::style::{CellAlign, CellStyle, NumberFormat, NumberKind};

use super::*;

/// A cell looks as it says itself, and in all it leaves out as its field says. A column is as wide
/// as its view says.
#[test]
fn cells_look_as_their_styles_say() {
    let mut fixture = viewed(&[
        ("Name", DatabaseFieldType::String),
        ("Price", DatabaseFieldType::Number),
    ]);
    let [name, price] = [0, 1].map(|at| fixture.fields[at]);
    for (row, (title, amount)) in [("Tent", 1234.5), ("Rope", 20.0), ("Total", 1254.5)]
        .into_iter()
        .enumerate()
    {
        fixture.set(row, name, DatabaseValue::String(title.into()));
        fixture.set(row, price, DatabaseValue::Number(amount));
    }
    let euros = CellStyle {
        color: Some(ChoiceColor::Green),
        number: Some(NumberFormat {
            kind: NumberKind::Currency("EUR".into()),
            decimals: Some(2),
            grouped: true,
            ..NumberFormat::default()
        }),
        ..CellStyle::default()
    };
    let total = CellStyle {
        bold: Some(true),
        background: Some(ChoiceColor::Yellow),
        ..CellStyle::default()
    };
    let note = CellStyle {
        italic: Some(true),
        align: Some(CellAlign::Center),
        color: Some(ChoiceColor::Red),
        ..CellStyle::default()
    };
    let last = fixture.row(2);
    let wide =
        DatabaseView::default().change_column(Database::VIEW_ID, ColumnRef::from(name), |held| {
            ViewColumn::WIDTH.set(held, &Some(260.0))
        });
    for edit in [
        SchemaField::STYLE
            .set(ObjectId::from_uuid(price), &euros)
            .into(),
        DatabaseRow::STYLES.put(last, &name, Some(&total)).into(),
        DatabaseRow::STYLES.put(last, &price, Some(&total)).into(),
        DatabaseRow::STYLES
            .put(fixture.row(1), &name, Some(&note))
            .into(),
        wide,
        DatabaseView::set_kind(Database::VIEW_ID, DatabaseViewKind::Spreadsheet),
    ] {
        fixture.edit(&edit);
    }
    fixture.settle();
    fixture.harness.snapshot("cells_look_as_their_styles_say");
}
