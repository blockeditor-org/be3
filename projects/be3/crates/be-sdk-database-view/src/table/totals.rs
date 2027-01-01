//! What stands below the columns of a table, worked out over the rows the view shows.

use std::collections::BTreeMap;

use be_sdk_beui::be_block_content::Edit;
use be_sdk_beui::beui::reactive::*;
use be_sdk_formula::{Cell, Function, Value};
use be_sdk_ui_database::{number_text, shown_text};
use be_type_database::database::DatabaseValue;
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use be_type_database::database_view::DatabaseView;
use uuid::Uuid;

use crate::sheets::{cell, held_as};
use crate::table::{Kept, TableView};

/// What may stand below a column, and what each is called.
pub const TOTALS: [(Function, &str); 5] = [
    (Function::Sum, "Sum"),
    (Function::Average, "Average"),
    (Function::Min, "Lowest"),
    (Function::Max, "Highest"),
    (Function::Count, "Count"),
];

/// What stands below a column.
#[derive(Clone, Debug, PartialEq)]
pub struct Total {
    pub name: &'static str,
    pub function: Function,
    pub text: String,
    /// Why it comes to nothing.
    pub wrong: Option<String>,
}

pub(super) fn watch_totals(view: Kept) -> Memo<BTreeMap<Uuid, Function>> {
    let totals = view.field(DatabaseView::TOTALS);
    create_memo(move || {
        totals.with(|totals| {
            let totals = DatabaseView::of_columns(totals).into_iter();
            let totals = totals.filter_map(|(column, total)| {
                let function = Function::named(&total.function)?;
                let known = TOTALS.iter().any(|(held, _)| *held == function);
                known.then_some((column, function))
            });
            totals.collect::<BTreeMap<Uuid, Function>>()
        })
    })
}

impl TableView {
    /// What stands below the column of `field`. Tracked.
    pub fn total(&self, field: Uuid) -> Option<Total> {
        let function = self.totals.with(|totals| totals.get(&field).copied())?;
        let (_, name) = TOTALS.into_iter().find(|(held, _)| *held == function)?;
        let values = self.with_field(field, |field| {
            self.labels.with(|labels| {
                self.groups.with(|groups| {
                    let rows = groups.iter().flat_map(|group| &group.rows);
                    let values = rows.filter_map(|id| {
                        let error = self.working(*id, field.id).and_then(|held| held.error);
                        match cell(self.row(*id)?.as_ref(), field, labels)? {
                            Cell::Value(value) => Some(value),
                            Cell::Formula(_) => error.map(Value::Error),
                        }
                    });
                    values.collect::<Vec<Value>>()
                })
            })
        })?;
        let value = function.over(values);
        let wrong = match &value {
            Value::Error(error) => Some(error.message()),
            _ => None,
        };
        let shown = |field: &DatabaseField| match held_as(value.clone(), field) {
            Some(DatabaseValue::Number(number)) if function != Function::Count => {
                number_text(number, &field.style.number)
            }
            Some(held) if function != Function::Count => self
                .labels
                .with_untracked(|labels| shown_text(&held.into(), field, labels)),
            _ => value.text(),
        };
        Some(Total {
            name,
            function,
            text: self.with_field(field, shown)?,
            wrong,
        })
    }

    pub fn set_total(&self, field: Uuid, function: Option<Function>) {
        if let Some(column) = untrack(|| self.column(Some(field))) {
            let function = function.map(Function::name);
            self.view
                .edit(|view| view.set_total(self.view_id(), column, function));
        }
    }

    /// Puts a sum below each column of numbers, and below the first, if that is another, how many
    /// there are; or takes away all there is.
    pub fn show_totals(&self, shown: bool) {
        let columns = self.columns.get_untracked();
        self.view.edit(|view| {
            let of_column = |(at, field): (usize, &DatabaseField)| match field.field_type {
                _ if !shown => None,
                DatabaseFieldType::Number => Some(Function::Sum),
                _ if at == 0 => Some(Function::Count),
                _ => None,
            };
            let held = DatabaseView::of_columns(&view.totals).into_values();
            let gone = held.map(|held| (held.column, None)).filter(|_| !shown);
            let set = columns
                .iter()
                .enumerate()
                .filter_map(|(at, field)| Some((field.column(), Some(of_column((at, field))?))));
            let edits = gone.chain(set).flat_map(|(column, function)| {
                let function = function.map(Function::name);
                view.set_total(self.view_id(), column, function).0
            });
            edits.collect::<Edit>()
        });
    }
}
