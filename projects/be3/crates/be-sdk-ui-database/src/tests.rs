use super::*;
use be_type_database::database_schema::DatabaseEnumOption;
use uuid::Uuid;

fn field(field_type: DatabaseFieldType) -> DatabaseField {
    DatabaseField {
        id: Uuid::new_v4(),
        inverse: None,
        name: "Field".to_owned(),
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
mod a_choice_since_deleted_is_shown_as_such_and_marked;
mod a_number_is_written_as_its_cell_or_its_field_says;
mod a_number_typed_as_it_is_written_is_read_again;
mod color_datetime_and_boolean_text_round_trip;
mod enum_value_formats_as_option_name;
mod invalid_typed_values_do_not_produce_replacements;
mod number_parsing_accepts_valid_and_rejects_invalid_and_empty;
mod string_empty_is_stored;
mod text_that_does_not_parse_is_kept_and_marked;
mod typed_numbers_clamp_to_configured_boundaries;

use be_type_database::{
    database::{DatabaseColor, DatabaseValue},
    database_schema::{DatabaseNumberOptions, DatabaseNumberScale},
};
