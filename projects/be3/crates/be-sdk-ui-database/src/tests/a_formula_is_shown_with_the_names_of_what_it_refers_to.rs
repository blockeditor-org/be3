use be_type_database::formula::{ReferredCell, ReferredColumn, ReferredRange, ReferredRows};

use super::*;

/// What isn't known by name says what it is.
#[test]
fn a_formula_is_shown_with_the_names_of_what_it_refers_to() {
    let [price, lost, table, unknown, row] = [1, 2, 3, 4, 5].map(Uuid::from_u128);
    let mut labels = ValueLabels::new();
    labels.fields.insert(price, "Price".into());
    let database = table;
    labels.rows.insert(RowRef { database, row }, "Tent".into());
    let label = BlockLabel {
        block_type: Uuid::nil(),
        icon: None,
        name: "Orders".into(),
        automatic: false,
        reach: Default::default(),
        deleted: false,
    };
    labels.blocks.insert(table, label);
    let column = |table: Option<Uuid>, field| {
        FormulaPiece::Column(ReferredColumn {
            table: table.map(BlockRef),
            field,
            rows: ReferredRows::All,
        })
    };
    let at = CellPlace {
        field: price,
        row,
        field_moves: true,
        row_moves: true,
    };
    let there = Some(BlockRef(table));
    let text = |text: &str| FormulaPiece::Text(text.into());
    let shown = |pieces: Vec<FormulaPiece>| {
        let formula = Formula {
            pieces,
            ..Formula::default()
        };
        shown_text(
            &CellValue::Formula(formula),
            &field(DatabaseFieldType::Number),
            &labels,
        )
    };
    assert_eq!(
        shown(vec![text("SUM("), column(None, price), text(")*2")]),
        "=SUM(Price)*2"
    );
    assert_eq!(
        shown(vec![column(there.map(Uuid::from), lost)]),
        "=Orders.a field"
    );
    assert_eq!(
        shown(vec![column(Some(unknown), price)]),
        "=another table.Price"
    );
    let cell = ReferredCell { table: there, at };
    assert_eq!(
        shown(vec![FormulaPiece::Cell(cell)]),
        "=Orders.Price of Tent"
    );
    let range = ReferredRange {
        table: there,
        from: at,
        to: at,
    };
    assert_eq!(
        shown(vec![FormulaPiece::Range(range)]),
        "=Orders.Price of Tent to Price of Tent"
    );
}
