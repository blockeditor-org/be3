use super::*;
use crate::database_view::root::filters::summary;
use be_sdk_database_view::sort::BlockLabels;
use be_type_database::database_view::{FilterCondition, ViewFilter};

#[test]
fn a_value_two_people_ticked_is_named_once() {
    let field = DatabaseField {
        id: Uuid::from_u128(1),
        name: "Hours".into(),
        field_type: DatabaseFieldType::Number,
        ..DatabaseField::default()
    };
    let filter = ViewFilter {
        column: Some(field.column()),
        condition: FilterCondition::AnyOf,
        values: [1.0, 2.0, 1.0]
            .map(|value| Wanted::Value(DatabaseValue::Number(value)).into())
            .into_iter()
            .collect(),
        misread: None,
    };
    let named = summary(&filter, &[field], &BlockLabels::default());
    assert_eq!(named, "Hours is 1, 2");
}
