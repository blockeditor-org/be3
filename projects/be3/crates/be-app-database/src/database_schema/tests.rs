use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_database::database_schema::{
    DatabaseField, DatabaseSchema, DatabaseSchemaContent, HoldsFields, SchemaField,
};
use uuid::Uuid;

use crate::database_schema::root::DatabaseSchemaRoot;

mod a_choice_option_takes_an_icon_and_can_be_closed_and_the_default;
mod a_damaged_field_says_so_until_its_type_is_chosen_again;
mod a_field_dragged_below_another_moves_after_it;
mod a_relation_field_names_the_database_it_links_to;
mod adding_a_field_appends_a_string_field;
mod an_option_of_a_newer_version_says_so_and_takes_no_edit;
mod configured_fields_paint_on_separate_lines;
mod in_a_narrow_pane_a_fields_line_wraps;
mod renaming_a_field_writes_the_new_name_to_the_block;

fn editor() -> BeuiTest<DatabaseSchemaRoot> {
    let block = Uuid::new_v4();
    let mut harness = BeuiTest::editing(block);
    harness.hold(None, DatabaseSchemaContent::default());
    harness.run();
    harness
}

fn held(harness: &BeuiTest<DatabaseSchemaRoot>) -> DatabaseSchemaContent {
    harness.content(None)
}

fn fields(harness: &BeuiTest<DatabaseSchemaRoot>) -> Vec<DatabaseField> {
    DatabaseSchema::fields_of(&held(harness))
}
