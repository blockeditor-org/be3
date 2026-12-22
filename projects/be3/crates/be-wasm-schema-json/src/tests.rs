use be_wasm_schema::Schema;

use super::*;

mod a_field_left_out_is_its_default;
mod a_field_the_type_does_not_have_is_refused_or_written_back;
mod a_serde_type_holds_a_schema_value;
mod a_text_that_is_not_the_type_says_where_and_why;
mod a_type_json_has_no_form_for_is_refused;
mod every_kind_of_value_reads_back;

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Look {
    #[default]
    #[schema(default)]
    Plain,
    Wide,
}

/// An enum with no default, so a field of it must be given.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum View {
    Main,
    Preview,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct Place {
    left: u16,
    look: Look,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct Settings {
    fixed: bool,
    size: u32,
    places: Vec<Place>,
    look: Option<Look>,
    #[schema(default = Some(3))]
    zoom: Option<u32>,
    looks: Vec<Look>,
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Shown {
    view: View,
}

/// A file whose own type is serde's.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Outer {
    name: String,
    #[serde(default, with = "crate::within")]
    settings: Settings,
}

fn text_of<T: Encode>(value: T) -> String {
    let unknown = Vec::new();
    Text { value, unknown }.to_text().unwrap()
}
