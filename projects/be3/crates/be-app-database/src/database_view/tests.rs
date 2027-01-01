use be_sdk_beui::testing::Host;
use std::cell::Cell;
use std::rc::Rc;
use std::{cmp::Ordering, collections::HashMap};

use be_block_model::Anchor;
use be_sdk_beui::be_block_content::{Edit, ObjectId};
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::beui::{Key, PointerButton, Pos2, Vec2};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_database::database::{
    CellValue, Database, DatabaseColor, DatabaseContent, DatabaseRow, DatabaseValue, Made, RowRef,
};
use be_type_database::database_schema::{
    DatabaseField, DatabaseFieldType, EnumOption, HoldsFields, SchemaField,
};
use be_type_database::database_view::{
    ColumnRef, DatabaseView, DatabaseViewContent, DatabaseViewKind, SortDirection, Wanted,
};
use uuid::Uuid;

use crate::database_view::groups::GroupKey;
use crate::database_view::root::data::{Data, Line, ViewData};
use crate::database_view::root::ui::EditorBody;
use crate::database_view::root::{DatabaseViewRoot, value_block_filter};
use crate::database_view::sort::{BlockLabels, sort_value};
use crate::root::DatabaseRoot;

mod a_blocked_row_lists_its_blockers_and_they_list_it_as_blocking;
mod a_calendar_lays_rows_out_by_their_date_and_opens_one_clicked;
mod a_calendar_of_dates_has_them_above_the_hours;
mod a_card_carried_down_its_column_opens_a_gap_where_it_would_land;
mod a_card_carried_into_another_column_lands_where_its_gap_opened;
mod a_card_carried_over_a_sorted_column_opens_its_gap_where_the_sort_puts_it;
mod a_card_over_a_sorted_column_lands_where_the_sort_has_it_once_a_card_arrives;
mod a_cell_gone_to_is_clear_of_the_columns_heads;
mod a_cell_or_field_of_a_newer_version_says_so_and_takes_no_edit;
mod a_damaged_cell_says_so_and_is_cleared_or_written_over;
mod a_filter_hides_the_rows_it_rejects;
mod a_filter_on_a_checkbox_asks_for_the_value_it_holds;
mod a_list_groups_rows_by_status_and_folds_the_closed_ones;
mod a_list_shows_each_row_by_its_short_id_and_opens_it_beside_the_list;
mod a_list_waits_for_the_rows_its_relations_name;
mod a_new_row_takes_each_choices_default;
mod a_new_view_beside_a_view_in_no_folder_goes_to_unfiled;
mod a_phone_opens_a_row_below_the_list_and_keeps_it_in_view;
mod a_prefix_is_listed_in_the_workspaces_prefixes_and_a_shared_one_says_so;
mod a_prefix_is_listed_once_its_workspace_may_be_edited;
mod a_relation_cell_shows_the_title_of_the_row_it_links_to;
mod a_row_added_leaves_the_list_scrolled_where_it_is;
mod a_row_scrolled_into_a_reused_line_opens_the_row_it_shows;
mod a_selected_row_someone_else_deletes_is_deselected;
mod a_sorted_kanban_moves_cards_between_columns_but_not_within_one;
mod a_sorted_view_refuses_manual_ordering;
mod a_spreadsheet_has_no_column_of_a_hidden_field;
mod a_tie_in_a_sorted_column_lands_where_the_list_order_breaks_it;
mod a_value_two_people_ticked_is_named_once;
mod a_view_and_its_table_are_each_changed_by_whoever_may;
mod a_view_kept_through_random_edits_is_as_one_made_anew;
mod a_view_of_a_kind_of_a_newer_version_says_so_and_takes_no_change;
mod a_view_of_a_table_out_of_reach_says_so;
mod a_week_and_a_plot_have_room_for_large_text;
mod a_week_of_a_low_month_is_as_high_as_its_busiest_day;
mod adding_a_page_links_a_new_text_block_to_the_row;
mod an_edit_costs_what_it_touches_whatever_the_number_of_rows;
mod arrow_keys_walk_the_spreadsheet_and_enter_steps_down;
mod block_values_sort_by_resolved_label_then_reference;
mod cards_sit_in_the_kanban_column_their_status_names;
mod changing_one_row_of_many_derives_and_lays_out_only_that_row;
mod clearing_the_last_row_selects_the_blank_line_in_its_place;
mod clicking_a_day_in_the_calendar_adds_a_row_on_it;
mod ctrl_shift_and_an_arrow_move_a_card_and_a_list_row;
mod dragging_a_kanban_card_moves_it_to_the_column_it_lands_in;
mod dragging_a_list_row_moves_it_within_and_between_groups;
mod filter_and_display_hangs_from_its_button_and_is_a_sheet_on_a_phone;
mod in_a_low_narrow_place_a_month_and_a_plot_scroll_with_the_heading;
mod in_a_narrow_place_the_heading_scrolls_away_with_the_rows_and_the_columns_heads_stay;
mod moving_a_card_within_and_across_kanban_columns;
mod moving_a_row_reorders_the_list_view;
mod new_starts_a_row_and_typing_names_it;
mod new_type_cells_render_and_a_boolean_cell_toggles;
mod new_values_sort_by_their_typed_order;
mod searching_a_table_keeps_the_rows_whose_title_matches;
mod searching_keeps_the_rows_whose_title_or_id_matches;
mod selected_row_string_edit_updates_the_database;
mod stepping_from_a_row_that_left_the_view_goes_on_from_its_place;
mod switching_to_kanban_stores_the_kind;
mod the_display_popover_scrolls_to_its_end_in_a_low_window;
mod the_fields_come_back_to_the_front_when_asked_for_again;
mod the_fields_open_beside_the_table_and_change_there;
mod the_filter_menu_keeps_only_the_rows_of_the_values_ticked;
mod the_scatter_plot_places_and_selects_a_point_for_each_row;
mod the_table_is_the_first_of_the_tabs_of_its_views;
mod typing_a_prefix_puts_it_in_front_of_every_row_id;
mod value_picker_filter_is_exact;
mod what_is_chosen_in_a_table_or_a_calendar_is_black_on_e_paper;

struct Fixture {
    harness: BeuiTest<DatabaseRoot>,
    database: Uuid,
    fields: Vec<Uuid>,
    data: Rc<Cell<Option<Data>>>,
}

impl Fixture {
    fn data(&self) -> Data {
        self.data
            .get()
            .expect("the fixture was opened with `viewed`")
    }

    fn row(&self, index: usize) -> ObjectId {
        self.database().rows.get_index(index).unwrap().id
    }

    fn card(&self, index: usize) -> String {
        format!("database-view.card.{}", self.row(index).as_uuid())
    }

    fn order(&self) -> Vec<ObjectId> {
        self.database().rows.iter().map(|row| row.id).collect()
    }

    fn run(&mut self) {
        self.harness.run();
    }

    fn settle(&mut self) {
        self.run();
    }

    fn database(&self) -> Database {
        self.harness.content::<DatabaseContent>(None).root()
    }

    fn edit(&mut self, edit: &Edit) {
        self.harness.edit::<DatabaseContent>(None, edit);
    }

    fn view_state(&self) -> DatabaseView {
        let table = self.harness.content::<DatabaseContent>(None);
        table
            .read(Database::VIEW_ID)
            .expect("a table has its own view")
    }

    /// Sets a cell, of a row it makes if need be: with an id of its own, which paintings show.
    fn set(&mut self, row: usize, field: Uuid, value: impl Into<CellValue>) {
        let id = |index: usize| ObjectId::from_uuid(Uuid::from_u128(ROWS + index as u128));
        let rows = self.order();
        let made = (rows.len()..=row).map(|index| {
            let blank = DatabaseRow::default();
            Database::ROWS.insert_as(id(index), ObjectId::ROOT, Anchor::End, &blank)
        });
        let mut edit: Edit = made.collect();
        let row = rows.get(row).copied().unwrap_or(id(row));
        let rows = self.database().rows;
        let held = rows
            .get(row)
            .map_or_else(DatabaseRow::default, |held| (**held).clone());
        edit.0.extend(
            held.set_cell(row, field, Some(value.into()), Made::default())
                .0,
        );
        self.edit(&edit);
    }

    fn option(&mut self, field: Uuid, name: &str) -> Uuid {
        let (id, edit) = SchemaField::add_option(field, name);
        self.edit(&edit);
        id
    }

    fn links(&mut self, field: Uuid, database: Uuid, multiple: bool, inverse: &str) {
        for edit in [
            SchemaField::set_links_to(field, Some(database)),
            SchemaField::set_multiple(field, multiple),
            SchemaField::set_inverse(field, inverse),
        ] {
            self.edit(&edit);
        }
    }

    fn sort_by(&mut self, column: Option<Uuid>, direction: SortDirection) {
        let sort = column.map(|column| (column.into(), direction));
        let edit = self.view_state().set_sort(Database::VIEW_ID, sort);
        self.edit(&edit);
    }

    fn lift(&mut self, from: Pos2, to: Pos2) {
        self.harness.down(from, PointerButton::Primary);
        self.harness.hover(from + Vec2::new(0.0, 8.0));
        self.harness.hover(to);
    }

    fn put(&mut self, at: Pos2) {
        self.harness.up(at, PointerButton::Primary);
        self.settle();
    }
}

struct Board {
    fixture: Fixture,
    status: Uuid,
    done: Uuid,
}

fn board(cards: &[(&str, bool)]) -> Board {
    let mut fixture = viewed(&[
        ("Status", DatabaseFieldType::Enum),
        ("Name", DatabaseFieldType::String),
    ]);
    let (status, name) = (fixture.fields[0], fixture.fields[1]);
    let todo = fixture.option(status, "To do");
    let done = fixture.option(status, "Done");
    for (index, (title, finished)) in cards.iter().enumerate() {
        let state = if *finished { done } else { todo };
        fixture.set(index, status, DatabaseValue::Enum(state));
        fixture.set(index, name, DatabaseValue::String((*title).into()));
    }
    fixture.edit(&DatabaseView::set_group_by(
        Database::VIEW_ID,
        Some(status.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Kanban,
    ));
    fixture.settle();
    Board {
        fixture,
        status,
        done,
    }
}

fn editor(fields: &[(&str, DatabaseFieldType)]) -> Fixture {
    open(fields, false)
}

fn viewed(fields: &[(&str, DatabaseFieldType)]) -> Fixture {
    open(fields, true)
}

fn open(fields: &[(&str, DatabaseFieldType)], keep_data: bool) -> Fixture {
    let mut database = DatabaseContent::default();
    let ids: Vec<Uuid> = fields
        .iter()
        .map(|(name, field_type)| {
            let (id, edit) = Database::add_field(*name, *field_type);
            database.apply(&edit);
            id
        })
        .collect();
    holding(database, ids, keep_data)
}

const ROWS: u128 = 0x7a1c_52e0_9b4d_4f36_8d2a_6c1e_0f93_b5d7;

fn holding(database_content: DatabaseContent, fields: Vec<Uuid>, keep_data: bool) -> Fixture {
    let database = Uuid::from_u128(0xdb_1002);
    let host = Host::default();
    host.set_editable(true);
    let owner = be_sdk_beui::testing::open(&host, database);
    let data = Rc::new(Cell::new(None::<Data>));
    let mut harness = match keep_data {
        false => BeuiTest::new(owner),
        true => {
            let editor = *owner;
            let keep = Rc::clone(&data);
            BeuiTest::with_view(owner, move || {
                let data = ViewData::of_table(editor);
                keep.set(Some(data));
                view! {
                    <Root>
                        <EditorBody data={data} />
                    </Root>
                }
            })
        }
    };
    harness.hold(None, database_content);
    harness.run();
    Fixture {
        harness,
        database,
        fields,
        data,
    }
}

/// A table of rows with these names, one a line.
fn named_table(names: &[&str]) -> Fixture {
    let mut fixture = viewed(&[
        ("Name", DatabaseFieldType::String),
        ("Note", DatabaseFieldType::String),
    ]);
    let name = fixture.fields[0];
    for (row, title) in names.iter().enumerate() {
        fixture.set(row, name, DatabaseValue::String((*title).into()));
    }
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Spreadsheet,
    ));
    fixture.settle();
    fixture
}

/// Thirty rows on one day, as each kind of view shows them.
fn many(kind: DatabaseViewKind) -> Fixture {
    let mut fixture = editor(&[
        ("Name", DatabaseFieldType::String),
        ("Status", DatabaseFieldType::Enum),
        ("On", DatabaseFieldType::Date),
        ("Size", DatabaseFieldType::Number),
    ]);
    let [name, status, on, size] = fixture.fields[..] else {
        unreachable!("the fixture has four fields");
    };
    let todo = fixture.option(status, "To do");
    let day = be_sdk_beui::beui::datetime::Date::new(2026, 3, 4).days();
    for row in 0..30 {
        fixture.set(row, name, DatabaseValue::String(format!("Row {row}")));
        fixture.set(row, status, DatabaseValue::Enum(todo));
        fixture.set(row, size, DatabaseValue::Number(row as f64));
    }
    fixture.set(0, on, DatabaseValue::Date(day));
    for edit in [
        DatabaseView::set_group_by(Database::VIEW_ID, Some(status.into())),
        DatabaseView::set_calendar_start(Database::VIEW_ID, Some(on.into())),
        DatabaseView::set_scatter_x(Database::VIEW_ID, Some(size.into())),
        DatabaseView::set_scatter_y(Database::VIEW_ID, Some(size.into())),
        DatabaseView::set_kind(Database::VIEW_ID, kind),
    ] {
        fixture.edit(&edit);
    }
    fixture.settle();
    fixture
}

fn text_editor() -> Fixture {
    editor(&[("Name", DatabaseFieldType::String)])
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
        misread: None,
    }
}

struct Tracker {
    fixture: Fixture,
    title: Uuid,
    status: Uuid,
    project: Uuid,
    backlog: Uuid,
    review: Uuid,
    done: Uuid,
}

impl Tracker {
    fn row(&self, index: usize) -> be_sdk_beui::be_block_content::ObjectId {
        self.fixture.database().rows.get_index(index).unwrap().id
    }

    fn line(&self, index: usize) -> String {
        format!("database-view.list.row.{}", self.row(index).as_uuid())
    }
}

fn tracker() -> Tracker {
    use be_type_database::database_schema::{ChoiceColor, ChoiceIcon};

    let mut fixture = editor(&[
        ("Title", DatabaseFieldType::String),
        ("Status", DatabaseFieldType::Enum),
        ("Priority", DatabaseFieldType::Enum),
        ("Project", DatabaseFieldType::Enum),
    ]);
    let (title, status, priority, project) = (
        fixture.fields[0],
        fixture.fields[1],
        fixture.fields[2],
        fixture.fields[3],
    );
    let mut choice =
        |field: Uuid, name: &str, icon: ChoiceIcon, color: ChoiceColor, closed: bool| {
            let id = fixture.option(field, name);
            for edit in [
                EnumOption::set_icon(id, icon),
                EnumOption::set_color(id, color),
                EnumOption::set_closed(id, closed),
            ] {
                fixture.edit(&edit);
            }
            id
        };
    let backlog = choice(
        status,
        "Backlog",
        ChoiceIcon::Backlog,
        ChoiceColor::Gray,
        false,
    );
    let started = choice(
        status,
        "In Progress",
        ChoiceIcon::Started,
        ChoiceColor::Yellow,
        false,
    );
    let review = choice(
        status,
        "In Review",
        ChoiceIcon::Review,
        ChoiceColor::Green,
        false,
    );
    let done = choice(status, "Done", ChoiceIcon::Done, ChoiceColor::Blue, true);
    let urgent = choice(
        priority,
        "Urgent",
        ChoiceIcon::Urgent,
        ChoiceColor::Orange,
        false,
    );
    let high = choice(priority, "High", ChoiceIcon::High, ChoiceColor::Gray, false);
    let wayland = choice(
        project,
        "Wayland",
        ChoiceIcon::None,
        ChoiceColor::Blue,
        false,
    );
    let beui = choice(
        project,
        "Beui",
        ChoiceIcon::None,
        ChoiceColor::Purple,
        false,
    );
    fixture.edit(&SchemaField::set_default(
        status,
        Some(DatabaseValue::Enum(backlog)),
    ));
    let rows = [
        (
            "Ctrl+Shift+I opens both the host's inspector and the app's",
            started,
            None,
            None,
        ),
        ("small protocols", review, None, Some(wayland)),
        (
            "beui: Text always lays out from Span children, reshaping only spans that change",
            review,
            None,
            Some(beui),
        ),
        ("freeze prep", backlog, Some(urgent), None),
        (
            "one wl_output per monitor",
            backlog,
            Some(high),
            Some(wayland),
        ),
        ("fractional scaling", backlog, None, Some(wayland)),
        ("be-host --session: system tray", done, None, Some(wayland)),
    ];
    for (index, (name, state, urgency, area)) in rows.into_iter().enumerate() {
        fixture.set(index, title, DatabaseValue::String(name.into()));
        fixture.set(index, status, DatabaseValue::Enum(state));
        if let Some(urgency) = urgency {
            fixture.set(index, priority, DatabaseValue::Enum(urgency));
        }
        if let Some(area) = area {
            fixture.set(index, project, DatabaseValue::Enum(area));
        }
    }
    fixture.edit(&Database::set_prefix("BE"));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.edit(&DatabaseView::set_group_by(
        Database::VIEW_ID,
        Some(status.into()),
    ));
    fixture.settle();
    Tracker {
        fixture,
        title,
        status,
        project,
        backlog,
        review,
        done,
    }
}
