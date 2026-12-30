use std::cmp::{Ordering, Reverse};
use std::rc::Rc;

use be_sdk_ui_database::block_reference_text;
use be_type_database::database::{CellValue, DatabaseRow, DatabaseValue, RowRef};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use be_type_database::database_view::{ColumnRef, SortDirection};
use beui::styled::Size;
use uuid::Uuid;

pub type BlockLabels = be_sdk_ui_database::ValueLabels;

pub const ROW_HEADER_WIDTH: f32 = 44.0;
pub const ROW_HEIGHT: Size = Size::Row;

pub fn next_sort(
    current: Option<(ColumnRef, SortDirection)>,
    column: ColumnRef,
) -> Option<(ColumnRef, SortDirection)> {
    match current {
        Some((sorted, SortDirection::Ascending)) if sorted == column => {
            Some((column, SortDirection::Descending))
        }
        Some((sorted, SortDirection::Descending)) if sorted == column => None,
        _ => Some((column, SortDirection::Ascending)),
    }
}

/// Where a row's value has it in a sorted view. Rows without one come last, or first in a
/// descending view.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SortPlace {
    Ascending(SortValue),
    Descending(Reverse<SortValue>),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SortValue {
    Text(Rc<str>),
    Number(OrderedNumber),
    /// By the place of its option among the field's, one that is gone after them all.
    Option(usize),
    Boolean(bool),
    Color([u8; 4]),
    /// The minutes of a date or a time.
    Date(i64),
    Block(Rc<str>, Uuid),
    Relation(Rc<str>, RowRef),
    None,
}

#[derive(Clone, Copy, Debug)]
pub struct OrderedNumber(f64);

impl Ord for OrderedNumber {
    fn cmp(&self, other: &Self) -> Ordering {
        // Adding zero turns -0.0 into 0.0.
        (self.0 + 0.0).total_cmp(&(other.0 + 0.0))
    }
}

impl PartialOrd for OrderedNumber {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for OrderedNumber {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for OrderedNumber {}

pub fn sort_place(
    row: &DatabaseRow,
    direction: SortDirection,
    field: &DatabaseField,
    labels: &BlockLabels,
) -> SortPlace {
    let value = match row.cell(field) {
        Some(CellValue::Value(value)) => sort_value(&value, field, labels),
        Some(CellValue::Links(links)) if !field.relation_options.multiple => {
            SortValue::Relation(labels.row(&links[0]).to_lowercase().into(), links[0])
        }
        Some(CellValue::Links(_) | CellValue::Formula(_)) | None => SortValue::None,
    };
    match direction {
        SortDirection::Ascending => SortPlace::Ascending(value),
        SortDirection::Descending => SortPlace::Descending(Reverse(value)),
    }
}

pub fn sort_value(value: &DatabaseValue, field: &DatabaseField, labels: &BlockLabels) -> SortValue {
    match value {
        DatabaseValue::String(text) => SortValue::Text(text.as_str().into()),
        DatabaseValue::Number(number) => SortValue::Number(OrderedNumber(*number)),
        DatabaseValue::Enum(id) => {
            let place = field.enum_options.iter().position(|held| held.id == *id);
            SortValue::Option(place.unwrap_or(usize::MAX))
        }
        DatabaseValue::Boolean(value) => SortValue::Boolean(*value),
        DatabaseValue::Color(color) => {
            SortValue::Color([color.red, color.green, color.blue, color.alpha])
        }
        DatabaseValue::Date(_) | DatabaseValue::LocalDateTime(_) => {
            value.minutes().map_or(SortValue::None, SortValue::Date)
        }
        DatabaseValue::Block(id) => {
            SortValue::Block(block_reference_text(id, &labels.blocks).into(), *id)
        }
    }
}

pub fn column_width(field_type: DatabaseFieldType) -> f32 {
    match field_type {
        DatabaseFieldType::String
        | DatabaseFieldType::Enum
        | DatabaseFieldType::Block
        | DatabaseFieldType::Relation
        | DatabaseFieldType::Date
        | DatabaseFieldType::LocalDateTime => 180.0,
        DatabaseFieldType::Number => 120.0,
        DatabaseFieldType::Boolean => 90.0,
        DatabaseFieldType::Color => 140.0,
    }
}

pub fn column_name(mut index: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            return name;
        }
        index = index / 26 - 1;
    }
}
