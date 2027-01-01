use std::collections::HashMap;

use be_lib_datetime::Date;
use be_type_database::database_view::ColumnRef;
use be_type_database::formula::{Formula, FormulaPiece};
use uuid::Uuid;

use crate::{Book, Cell, Column, Error, Going, Gone, Place, Row, Source, Table, Value};

/// A book typed as a person would: a cell that starts with `=` is a formula.
#[derive(Default)]
struct Sheets {
    book: Book,
    tables: HashMap<Uuid, Table>,
    today: i64,
}

const COSTS: Uuid = Uuid::from_u128(0x100);
const BUDGET: Uuid = Uuid::from_u128(0x200);
const ASSUMPTIONS: Uuid = Uuid::from_u128(0x300);
/// An empty table, whose cells the tests type formulas into.
const SCRATCH: Uuid = Uuid::from_u128(0x400);

fn column_id(table: Uuid, at: usize) -> ColumnRef {
    ColumnRef::Field(Uuid::from_u128(table.as_u128() << 16 | at as u128))
}

fn row_id(table: Uuid, at: usize) -> Uuid {
    Uuid::from_u128(table.as_u128() << 32 | at as u128)
}

/// The cell `column` and `row` along, counted from 0.
fn at(table: Uuid, column: usize, row: usize) -> Place {
    Place {
        table,
        column: column_id(table, column),
        row: row_id(table, row),
    }
}

fn typed(text: &str) -> Value {
    match text {
        "TRUE" => Value::Bool(true),
        "FALSE" => Value::Bool(false),
        _ => match (text.parse(), Date::parse_iso(text)) {
            (Ok(number), _) => Value::Number(number),
            (_, Some(date)) => Value::Date(date.days()),
            _ => Value::Text(text.to_owned()),
        },
    }
}

/// A value as the tests write it: a text in quotes, and nothing for a blank.
fn told(value: &Value) -> String {
    match value {
        Value::Text(text) => format!("\"{text}\""),
        other => other.text(),
    }
}

impl Sheets {
    /// The tables of the design, in small.
    fn sample() -> Self {
        let mut sheets = Self::default();
        sheets.add(
            ASSUMPTIONS,
            "Assumptions",
            &["Name", "Value"],
            &["People|6", "Day rate|420", "Tax rate|0.21"],
        );
        sheets.add(
            COSTS,
            "Monthly costs",
            &[
                "Item", "Category", "Each", "Seats", "Monthly", "Renews", "Keep",
            ],
            &[
                "Design suite|Software|54|=Assumptions.People||2026-03-14|TRUE",
                "Code hosting|Software|19|2||2026-05-02|TRUE",
                "Studio rent|Office|1450|1||2026-12-31|FALSE",
                "Cleaning|Office|85|4|||",
            ],
        );
        sheets.add(
            BUDGET,
            "Budget",
            &["Category", "Budget", "Planned", "Left"],
            &["Software|14000", "Office|26000", "Travel|15000"],
        );
        sheets.add(
            SCRATCH,
            "Scratch",
            &["A name", "B2B", "C"],
            &["||", "||", "||"],
        );
        sheets.set_column(COSTS, 4, "Each * Seats");
        sheets.set_column(
            BUDGET,
            2,
            "SUMIF([Monthly costs].Category, Category, [Monthly costs].Monthly) * 12",
        );
        sheets.set_column(BUDGET, 3, "Budget - Planned");
        sheets.today = Date::new(2026, 2, 3).days();
        sheets.book.set_today(sheets.today);
        sheets
    }

    fn add(&mut self, id: Uuid, name: &str, columns: &[&str], rows: &[&str]) {
        let columns = columns.iter().enumerate().map(|(at, name)| Column {
            column: column_id(id, at),
            name: (*name).to_owned(),
            options: Vec::new(),
            formula: None,
        });
        let blank = |at: usize| Row {
            id: row_id(id, at),
            ..Row::default()
        };
        let table = Table {
            name: name.to_owned(),
            columns: columns.collect(),
            rows: (0..rows.len()).map(blank).collect(),
        };
        self.change(id, |held| *held = table);
        for (row, cells) in rows.iter().enumerate() {
            for (column, text) in cells.split('|').enumerate() {
                self.put(at(id, column, row), text);
            }
        }
    }

    /// Changes a table, and returns the cells the change has to be worked out again for.
    fn change(&mut self, id: Uuid, change: impl FnOnce(&mut Table)) -> Vec<Place> {
        let table = self.tables.entry(id).or_default();
        change(table);
        self.book.set_table(id, Source::Table(table.clone()))
    }

    fn set_column(&mut self, id: Uuid, column: usize, text: &str) -> Vec<Place> {
        let formula = self.read(id, text);
        self.change(id, |table| table.columns[column].formula = Some(formula))
    }

    fn read(&self, table: Uuid, text: &str) -> Formula {
        let read = self.book.read(table, text);
        assert!(read.needs.is_empty(), "{text} needs {:?}", read.needs);
        read.formula
    }

    fn put(&mut self, place: Place, text: &str) -> Vec<Place> {
        let cell = match text.strip_prefix('=') {
            Some(text) => Some(Cell::Formula(self.read(place.table, text))),
            None => (!text.is_empty()).then(|| Cell::Value(typed(text))),
        };
        self.put_cell(place, cell)
    }

    fn put_cell(&mut self, place: Place, cell: Option<Cell>) -> Vec<Place> {
        let table = self.tables.get_mut(&place.table).expect("no such table");
        let row = table.rows.iter_mut().find(|row| row.id == place.row);
        let row = row.expect("no such row");
        match cell {
            Some(cell) => row.cells.insert(place.column, cell),
            None => row.cells.remove(&place.column),
        };
        self.book.set_row(place.table, row.clone())
    }

    fn value(&mut self, place: Place) -> Value {
        self.book.value(place)
    }

    fn told(&mut self, place: Place) -> String {
        told(&self.value(place))
    }

    /// What `text` comes to in the cell `place`, which keeps it.
    fn result(&mut self, place: Place, text: &str) -> Value {
        self.put(place, &format!("={text}"));
        self.value(place)
    }

    fn shown(&self, table: Uuid, text: &str) -> String {
        let formula = self.read(table, text);
        self.book.show(table, &formula).text
    }
}

mod a_cell_of_its_own_wins_over_the_column;
mod a_change_gives_what_working_it_all_out_does;
mod a_choice_is_what_it_is_called_now;
mod a_column_is_this_row_or_all_as_its_function_takes_it;
mod a_copy_moves_what_was_typed_as_a1;
mod a_formula_follows_new_names_and_another_order;
mod a_formula_past_its_limits_is_an_error;
mod a_long_chain_and_a_long_column_are_worked_out;
mod a_range_closes_up_over_a_corner_that_goes;
mod a_table_closes_its_ranges_up_over_rows_about_to_go;
mod a_total_is_what_the_function_makes_of_a_column;
mod a_word_is_told_what_it_may_be_meant_as;
mod names_are_shown_as_they_can_be_read_again;
mod only_what_depends_on_a_change_is_worked_out_again;
mod rows_past_the_end_are_asked_for;
mod the_grammar_is_as_recorded;
mod today_is_worked_out_again_the_next_day;
mod two_tables_of_one_name_are_told_apart;
mod what_a_formula_would_come_to_is_told_before_it_is_kept;
mod what_depends_on_itself_is_a_loop;
mod what_is_gone_says_so;
mod what_named_nothing_stays_a_word;
mod what_was_typed_is_told_in_parts;
