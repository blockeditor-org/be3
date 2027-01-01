use crate::database_view::ColumnRef;
use crate::formula::{
    ColumnWritten, Formula, FormulaChoice, FormulaColumn, FormulaPiece, FormulaRows,
};
use be_block_model::BlockRef;
use uuid::Uuid;

#[test]
fn a_formula_names_the_copy_of_a_table() {
    let [table, copy, other, field] = [1, 2, 3, 4].map(Uuid::from_u128);
    let formula = |table: Uuid| Formula {
        pieces: vec![
            FormulaPiece::Column(FormulaColumn {
                table: Some(BlockRef(table)),
                column: ColumnRef::Field(field),
                rows: FormulaRows::All,
                written: ColumnWritten::Name,
            }),
            FormulaPiece::Text("+".to_owned()),
            FormulaPiece::Column(FormulaColumn {
                table: None,
                column: ColumnRef::inverse(table, field),
                rows: FormulaRows::This,
                written: ColumnWritten::Name,
            }),
            FormulaPiece::Text("=".to_owned()),
            FormulaPiece::Choice(FormulaChoice {
                table: Some(BlockRef(other)),
                column: ColumnRef::Field(field),
                option: field,
            }),
        ],
        ..Formula::default()
    };
    assert_eq!(formula(table).relinked(table, copy), Some(formula(copy)));
    assert_eq!(formula(table).relinked(copy, table), None);
}
