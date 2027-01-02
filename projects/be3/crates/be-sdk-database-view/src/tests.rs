use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::Duration;

use be_sdk_beui::be_block_content::Edit;
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{Root, ThemeKind};
use be_sdk_beui::beui::{Key, Modifiers, PointerButton, Vec2};
use be_sdk_beui::{BeuiRoot, Editor};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_sdk_ui_database::{ValueLabels, cell_text, typed_cell};
use be_type_database::database::{
    Database, DatabaseColor, DatabaseContent, DatabaseValue, Made, RowRef,
};
use be_type_database::database_schema::{
    DatabaseField, DatabaseFieldType, HoldsFields, SchemaField,
};
use be_type_database::database_view::{DatabaseView, DatabaseViewKind, SortDirection, Wanted};
use be_type_database::style::{CellStyle, NumberFormat, NumberKind, StylePart};
use uuid::Uuid;

use crate::grid::Grid;
use crate::sort::{BlockLabels, sort_value};
use crate::table::{TableView, value_block_filter};

mod a_cell_pressed_is_named_in_the_formula_typed;
mod a_column_fits_what_it_holds;
mod a_column_is_drawn_wider_and_its_width_is_kept;
mod a_column_is_worked_out_and_a_cell_typed_over_it;
mod a_copied_or_filled_formula_reads_as_far_away;
mod a_date_and_numbered_words_alone_are_counted_on;
mod a_deleted_choice_is_copied_as_itself_and_never_as_what_it_shows;
mod a_finger_selects_scrolls_and_draws_the_selection_wider;
mod a_formula_follows_the_cells_it_reads;
mod a_formula_is_typed_by_names_that_are_suggested;
mod a_formula_past_the_end_makes_the_rows_it_names;
mod a_formula_pasted_in_another_table_is_what_it_came_to;
mod a_formula_reads_another_table;
mod a_formula_says_that_its_table_is_kept_from_one_or_gone;
mod a_highlight_and_a_color_show_on_the_cells_selected;
mod a_link_from_another_row_is_kept_whatever_is_typed_over_it;
mod a_number_typed_with_its_sign_sets_how_its_cell_writes_it;
mod a_press_on_a_head_selects_its_column_and_its_menu_sorts;
mod a_range_is_selected_by_a_drag_or_with_shift;
mod a_screen_reader_hears_the_grid_and_the_cell_selected;
mod a_series_goes_on_from_what_is_filled_over_the_rest_selected;
mod an_edit_costs_what_it_touches_whatever_the_number_of_rows;
mod block_values_sort_by_resolved_label_then_reference;
mod cells_are_cut_and_pasted_and_one_undo_takes_it_back;
mod cells_look_as_they_and_their_columns_are_styled;
mod enter_goes_back_to_where_the_tabs_began;
mod keys_go_to_the_ends_of_what_is_filled_and_select_rows_and_columns;
mod keys_set_the_weight_of_the_cells_or_of_the_column_selected;
mod new_values_sort_by_their_typed_order;
mod one_cell_pasted_over_a_range_fills_it;
mod rows_are_sorted_and_filtered_by_what_formulas_come_to;
mod styles_go_along_as_cells_are_copied_and_filled;
mod text_from_another_program_is_pasted_and_what_does_not_fit_is_marked;
mod the_corner_of_the_selection_fills_on;
mod the_formula_of_a_column_is_typed_over_its_head;
mod the_menu_of_the_cells_opens_by_a_secondary_press_or_a_key;
mod totals_stand_below_the_columns;
mod typing_starts_in_the_cell_and_enter_or_tab_go_on;
mod value_picker_filter_is_exact;

struct TableRoot;

be_sdk_test::test_editor!(TableRoot);

#[component]
impl BeuiRoot for TableRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Grid data={TableView::of_table(editor)} />
            </Root>
        }
    }
}

const TABLE: Uuid = Uuid::from_u128(0xdb_1002);

/// A table shown by its own view, with these fields, and their ids.
fn table(fields: &[(&str, DatabaseFieldType)]) -> (BeuiTest<TableRoot>, Vec<Uuid>) {
    let mut content = DatabaseContent::default();
    let mut add = |(name, kind): &(&str, DatabaseFieldType)| {
        let (id, edit) = Database::add_field(*name, *kind);
        content.apply(&edit);
        id
    };
    let ids = fields.iter().map(&mut add).collect();
    let mut harness = BeuiTest::<TableRoot>::editing(TABLE);
    harness.hold(None, content);
    harness.store().keep_history::<DatabaseContent>(None);
    harness.run();
    (harness, ids)
}

/// A table of text with these cells, named A, B and so on.
fn words(rows: &[&[&str]]) -> (BeuiTest<TableRoot>, Vec<Uuid>) {
    let wide = rows.iter().map(|row| row.len()).max().unwrap_or(0);
    let names = ["A", "B", "C", "D"];
    let fields = names[..wide]
        .iter()
        .map(|name| (*name, DatabaseFieldType::String));
    let (mut harness, ids) = table(&fields.collect::<Vec<_>>());
    fill(&mut harness, &ids, rows);
    (harness, ids)
}

/// A table of numbers, in which Cost is there to be worked out.
fn numbers() -> (BeuiTest<TableRoot>, Vec<Uuid>) {
    let kinds = ["Each", "Seats", "Cost"].map(|name| (name, DatabaseFieldType::Number));
    let (mut harness, fields) = table(&kinds);
    fill(&mut harness, &fields, &[&["2", "3"], &["5", "7"]]);
    (harness, fields)
}

/// Puts these texts in the cells, as if they were typed there.
fn fill(harness: &mut BeuiTest<TableRoot>, fields: &[Uuid], rows: &[&[&str]]) {
    let content = harness.content::<DatabaseContent>(None);
    let held = content.root().fields();
    let labels = ValueLabels::new();
    let mut cells = Vec::new();
    for (line, row) in rows.iter().enumerate() {
        for (id, text) in fields.iter().zip(*row) {
            let field = held.iter().find(|field| field.id == *id).unwrap();
            let (value, _) = typed_cell(text, field, &field.style, &labels);
            cells.push((line, *id, value));
        }
    }
    let edit = Database::set_cells(&content, Made::default(), cells, false);
    harness.edit::<DatabaseContent>(None, &edit);
    harness.run();
}

/// What the cells say, a line a row.
fn said(harness: &BeuiTest<TableRoot>) -> String {
    let table = harness.content::<DatabaseContent>(None).root();
    let (fields, labels) = (table.fields(), ValueLabels::new());
    let rows = table.rows.iter().map(|row| {
        let cells = fields.iter().map(|field| cell_text(row, field, &labels));
        cells.collect::<Vec<String>>().join("|")
    });
    rows.collect::<Vec<String>>().join("\n")
}

fn cell(line: usize, field: Uuid) -> String {
    format!("database-view.cell.{line}.{field}")
}

/// Selects the cell, which a second press would type in.
fn pick(harness: &mut BeuiTest<TableRoot>, line: usize, field: Uuid) {
    harness.advance(Duration::from_secs(1));
    harness.click(cell(line, field));
    harness.run();
}

/// Types this in the cell, in place of what it holds.
fn enter(harness: &mut BeuiTest<TableRoot>, line: usize, field: Uuid, text: &str) {
    pick(harness, line, field);
    harness.type_text(text);
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
}

/// What the rows show of these fields, a line a row, results in the place of their formulas.
fn shown(harness: &mut BeuiTest<TableRoot>, fields: &[Uuid], rows: usize) -> String {
    pick(harness, 0, fields[0]);
    let last = fields.len() - 1;
    for _ in 0..last {
        harness.key(Key::ArrowRight, Modifiers::SHIFT);
    }
    for _ in 1..rows {
        harness.key(Key::ArrowDown, Modifiers::SHIFT);
    }
    copied_text(harness).concat().replace('\t', "|")
}

fn undo(harness: &mut BeuiTest<TableRoot>) {
    harness.editor().undo(TABLE);
    harness.run();
}

fn copied_text(harness: &mut BeuiTest<TableRoot>) -> Vec<String> {
    harness.key(Key::C, Modifiers::CTRL);
    harness.take_copied_text()
}

fn order(
    a: &DatabaseValue,
    b: &DatabaseValue,
    field: &DatabaseField,
    labels: &BlockLabels,
) -> Ordering {
    sort_value(a, field, labels).cmp(&sort_value(b, field, labels))
}

fn field(field_type: DatabaseFieldType) -> DatabaseField {
    DatabaseField {
        id: Uuid::new_v4(),
        inverse: None,
        name: "Field".into(),
        field_type,
        enum_options: Vec::new(),
        number_options: Default::default(),
        block_type: None,
        relation_options: Default::default(),
        default: None,
        formula: None,
        style: Default::default(),
        misread: None,
    }
}

/// How the cell looks that `field` has in the row at `line`.
fn style(harness: &BeuiTest<TableRoot>, line: usize, field: Uuid) -> CellStyle {
    let table = harness.content::<DatabaseContent>(None).root();
    let held = table.fields().into_iter().find(|held| held.id == field);
    table.rows[line].style(&held.unwrap())
}

/// Has the cells of the row at `line` look so, as one edit.
fn restyle(harness: &mut BeuiTest<TableRoot>, line: usize, field: Uuid, parts: &[StylePart]) {
    let table = harness.content::<DatabaseContent>(None).root();
    let held = table.fields().into_iter().find(|held| held.id == field);
    let row = &table.rows[line];
    let edit = row.set_style(row.id, &held.unwrap(), parts.iter().cloned());
    harness.edit::<DatabaseContent>(None, &edit);
    harness.run();
}

fn currency(code: &str) -> NumberFormat {
    NumberFormat::of(NumberKind::Currency(code.to_owned()))
}
