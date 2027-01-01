use be_block_model::{Edit, ObjectId};
use be_type_database::database::{Database, DatabaseContent, DatabaseRow, DatabaseValue};
use be_type_database::database_schema::SchemaField;
use be_type_database::formula::{Formula, FormulaPiece};
use uuid::Uuid;

use crate::book::{Book, Column, Row, Source, Table};
use crate::text::Going;

/// The edit that closes the ranges of the table's own formulas up over the rows and columns that
/// `is_going` says are about to be deleted from it, for the same step (`Book::without`).
pub fn close_ranges(content: &DatabaseContent, is_going: impl Fn(Going) -> bool) -> Edit {
    // The formulas don't name their own table, so it may go by any id.
    let table = Uuid::nil();
    let fields = content.ids(ObjectId::ROOT, Database::FIELDS);
    let rows = content.ids(ObjectId::ROOT, Database::ROWS);
    let of_fields = fields.iter().filter_map(|field| {
        let formula = content.field(*field, SchemaField::FORMULA)?;
        Some((*field, None, formula))
    });
    let of_rows = rows.iter().flat_map(|row| {
        let values = content.field(*row, DatabaseRow::VALUES);
        let formulas = values.iter().filter_map(|(field, value)| match value {
            DatabaseValue::Formula(formula) => Some((*row, Some(*field), formula.clone())),
            _ => None,
        });
        formulas.collect::<Vec<_>>()
    });
    let formulas = of_fields.chain(of_rows).filter(|(_, _, formula)| {
        let own = |piece: &FormulaPiece| {
            matches!(piece, FormulaPiece::Range(range) if range.table.is_none())
        };
        formula.pieces.iter().any(own)
    });
    let formulas: Vec<(ObjectId, Option<Uuid>, Formula)> = formulas.collect();
    if formulas.is_empty() {
        return Edit::default();
    }
    let mut book = Book::default();
    let columns = fields.iter().map(|field| Column {
        column: field.as_uuid().into(),
        name: String::new(),
        options: Vec::new(),
        formula: None,
    });
    let rows = rows.iter().map(|row| Row {
        id: row.as_uuid(),
        ..Row::default()
    });
    book.set_table(
        table,
        Source::Table(Table {
            columns: columns.collect(),
            rows: rows.collect(),
            ..Table::default()
        }),
    );
    let mut edit = Edit::default();
    for (holder, field, formula) in formulas {
        let Some(formula) = book.without(table, &formula, &is_going) else {
            continue;
        };
        edit.0.extend(match field {
            Some(field) => {
                let formula = DatabaseValue::Formula(formula);
                Database::set_value(holder, field, Some(&formula)).0
            }
            None => SchemaField::set_formula(holder.as_uuid(), Some(formula)).0,
        });
    }
    edit
}
