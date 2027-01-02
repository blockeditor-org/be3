//! What is typed as a formula, in a cell or for a whole column.

use be_sdk_beui::be_block_content::{Edit, ObjectId};
use be_sdk_beui::be_sdk::ContentGesture;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{ContentProjection, EditorExt as _, LiveExt as _};
use be_sdk_formula::{Typed, closed};
use be_type_database::database::{CellValue, Database, DatabaseContent, DatabaseValue};
use be_type_database::database_schema::{DatabaseField, SchemaField};
use be_type_database::formula::Formula;
use uuid::Uuid;

use super::cells::{Held, SetCell, operate};
use crate::table::{Line, TableView};

/// What was typed before the tables it names were at hand.
#[derive(Clone, PartialEq)]
pub(super) enum Waiting {
    Cells(Vec<SetCell>),
    Column {
        cell: Option<Line>,
        field: Uuid,
        formula: String,
    },
}

impl TableView {
    /// Sets what is typed once the tables it names are there.
    pub(super) fn settle_waiting(self) {
        create_effect(move || {
            let waiting = self.waiting.get();
            let ready = waiting.iter().map(|waiting| match waiting {
                Waiting::Cells(cells) => self.is_known(cells),
                Waiting::Column { formula, .. } => self.sheets.seek(formula),
            });
            let ready: Vec<bool> = ready.collect();
            if !ready.contains(&true) {
                return;
            }
            let (now, later): (Vec<_>, Vec<_>) = waiting
                .into_iter()
                .zip(ready)
                .partition(|(_, ready)| *ready);
            self.waiting
                .set(later.into_iter().map(|(waiting, _)| waiting).collect());
            untrack(|| {
                for (waiting, _) in now {
                    match waiting {
                        Waiting::Cells(cells) => self.change_cells(cells, true),
                        Waiting::Column {
                            cell,
                            field,
                            formula,
                        } => self.type_formula(cell, field, &formula),
                    }
                }
            });
        });
    }

    /// Whether every table is there that a formula typed in `cells` names. Tracked.
    fn is_known(&self, cells: &[SetCell]) -> bool {
        let known = cells.iter().filter_map(|cell| match &cell.held {
            Held::Typed(formula) => Some(self.sheets.seek(formula)),
            _ => None,
        });
        known.collect::<Vec<bool>>().into_iter().all(|known| known)
    }

    /// Whether `cells` are only set later, as a formula in them names a table that is not there yet.
    pub(super) fn waits(&self, cells: &[SetCell]) -> bool {
        let waits = !untrack(|| self.is_known(cells));
        if waits {
            let cells = Waiting::Cells(cells.to_vec());
            self.waiting.update(|waiting| waiting.push(cells));
        }
        waits
    }

    /// Has the cell worked out from the formula, without the `=` before it: with its column, where
    /// that has one, or else alone. With no cell it is the column's in any case, and nothing takes
    /// the formula off it.
    pub fn type_formula(&self, cell: Option<Line>, field: Uuid, formula: &str) {
        let is_of_column = |field: &DatabaseField| field.formula.is_some();
        let has_formula = untrack(|| self.with_field(field, is_of_column)) == Some(true);
        if let Some(line) = cell.filter(|_| !has_formula) {
            self.change_cells(vec![SetCell::typed(line, field, formula)], true);
            return;
        }
        // One that is typed away in a cell is not taken off its column.
        if self.table_read_only.get_untracked() || cell.is_some() && formula.trim().is_empty() {
            return;
        }
        if !untrack(|| self.sheets.seek(formula)) {
            let waiting = Waiting::Column {
                cell,
                field,
                formula: formula.to_owned(),
            };
            self.waiting.update(|held| held.push(waiting));
            return;
        }
        let Some(table) = self.database_id.get_untracked() else {
            return;
        };
        let content = self.editor.content_signal::<DatabaseContent>(table);
        let step = content.begin_gesture();
        let formula = match formula.trim().is_empty() {
            true => None,
            false => Some(self.read_making(formula, &content, step)),
        };
        // What was typed over the column's formula stays as that is another.
        let edit = match has_formula || formula.is_none() {
            true => Ok(SchemaField::set_formula(field, formula)),
            false => content.read(|content| Database::work_out_field(content, field, formula)),
        };
        let mut edit = edit.unwrap_or_default();
        if let Some(Line::Row(row)) = cell {
            edit.0.extend(Database::set_value(row, field, None).0);
        }
        content.operate_in(step, edit);
        content.commit_gesture(step);
    }

    /// Has the whole column worked out from the cell's formula.
    pub fn work_out_column(&self, formula: Formula, field: Uuid) {
        let Some(table) = self.database_id.get_untracked() else {
            return;
        };
        let content = self.editor.content_signal::<DatabaseContent>(table);
        let edit = content.read(|content| Database::work_out_field(content, field, Some(formula)));
        content.operate(edit.unwrap_or_default());
    }

    /// The cells that hold these formulas, each by its row's place, in a table that has the rows
    /// they name.
    pub(super) fn settle(
        &self,
        formulas: Vec<(usize, Uuid, Held)>,
        content: &ContentProjection<DatabaseContent>,
        step: Option<ContentGesture>,
    ) -> Vec<(usize, Uuid, Option<CellValue>)> {
        let Some(step) = step.filter(|_| !formulas.is_empty()) else {
            return Vec::new();
        };
        let copies = formulas
            .iter()
            .filter(|(_, _, held)| !matches!(held, Held::Typed(_)));
        if let Some(rows) = copies.map(|(place, ..)| place + 1).max() {
            self.make_rows(content, Some(step), rows);
        }
        let formulas = formulas.into_iter().map(|(place, field, held)| {
            let formula = match held {
                Held::Typed(formula) => Some(self.read_making(&formula, content, step)),
                Held::Copied {
                    formula,
                    columns,
                    rows,
                } => self
                    .sheets
                    .with(|book, own| book.copied(own, &formula, columns, rows)),
                Held::Value(_) => None,
            };
            let is_columns = |held: &DatabaseField| held.formula == formula;
            let is_columns = untrack(|| self.with_field(field, is_columns)) == Some(true);
            let formula = formula.filter(|_| !is_columns);
            let cell = formula.map(|formula| DatabaseValue::Formula(formula).into());
            (place, field, cell)
        });
        formulas.collect()
    }

    /// Reads a formula, making the rows past the end of the tables that it names.
    fn read_making(
        &self,
        typed: &str,
        content: &ContentProjection<DatabaseContent>,
        step: ContentGesture,
    ) -> Formula {
        let typed = closed(typed.trim());
        let read = || {
            let read = self.sheets.with(|book, own| book.read(own, &typed));
            read.unwrap_or_default()
        };
        let Typed { formula, needs, .. } = read();
        if needs.is_empty() {
            return formula;
        }
        for (table, rows) in needs {
            if Some(table) == self.database_id.get_untracked() {
                self.make_rows(content, Some(step), rows);
            } else if untrack(|| self.editor.can_edit(table).get()) {
                let content = self.editor.content_signal::<DatabaseContent>(table);
                self.make_rows(&content, None, rows);
            }
        }
        read().formula
    }

    /// Has the table have at least that many rows.
    fn make_rows(
        &self,
        content: &ContentProjection<DatabaseContent>,
        step: Option<ContentGesture>,
        rows: usize,
    ) {
        let edit = content.read(|content| {
            let held = content.ids(ObjectId::ROOT, Database::ROWS).len();
            let Some(last) = rows.checked_sub(1).filter(|last| *last >= held) else {
                return Edit::default();
            };
            // A cell with no links is one of a row that is there.
            let blank = (last, Uuid::nil(), Some(CellValue::Links(Vec::new())));
            Database::set_cells(content, self.made(), [blank], true)
        });
        if let Ok(edit) = edit
            && !edit.0.is_empty()
        {
            operate(content, step, edit);
        }
    }
}
