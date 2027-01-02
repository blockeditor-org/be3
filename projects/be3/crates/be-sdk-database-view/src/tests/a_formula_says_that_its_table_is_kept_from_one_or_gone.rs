use super::*;
use be_sdk_beui::be_block_content::BlockContent as _;
use be_sdk_beui::{AccessLevel, BlockInfo, BlockParent};
use be_type_database::formula::{ColumnWritten, Formula, FormulaColumn, FormulaPiece, FormulaRows};

const COSTS: Uuid = Uuid::from_u128(0xdb_1003);

/// What is known of the other table comes after the formula, and its content never does.
#[test]
fn a_formula_says_that_its_table_is_kept_from_one_or_gone() {
    let known = BlockInfo::new(COSTS, DatabaseContent::CONTENT_TYPE, BlockParent::Root);
    let kept = BlockInfo {
        access: AccessLevel::None,
        ..known.clone()
    };
    let gone = BlockInfo {
        deleted: true,
        ..known
    };
    for (info, code) in [(kept, "#ACCESS"), (gone, "#REF")] {
        let (mut harness, fields) = table(&[("Sum", DatabaseFieldType::Number)]);
        let column = FormulaPiece::Column(FormulaColumn {
            table: Some(COSTS.into()),
            column: Uuid::from_u128(1).into(),
            rows: FormulaRows::All,
            written: ColumnWritten::Name,
        });
        let formula = Formula {
            pieces: vec![
                FormulaPiece::Text("SUM(".to_owned()),
                column,
                FormulaPiece::Text(")".to_owned()),
            ],
            ..Formula::default()
        };
        let content = harness.content::<DatabaseContent>(None);
        let set = Some(DatabaseValue::Formula(formula).into());
        let edit = Database::set_cell(&content, Made::default(), 0, fields[0], set);
        harness.edit::<DatabaseContent>(None, &edit);
        harness.run();
        assert_eq!(shown(&mut harness, &fields, 1), "#LOADING");

        harness.store().add_block(info);
        harness.run();
        assert_eq!(shown(&mut harness, &fields, 1), code);
    }
}
