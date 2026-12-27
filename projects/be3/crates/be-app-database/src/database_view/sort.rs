use std::cmp::Ordering;
use std::rc::Rc;

use be_sdk_ui_database::block_reference_text;
use be_type_database::database::{DatabaseRow, DatabaseValue};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use be_type_database::database_view::{DatabaseViewSort, SortDirection, ViewFilter};
use beui::styled::Size;
use uuid::Uuid;

pub type BlockLabels = be_sdk_ui_database::ValueLabels;

pub const ROW_HEADER_WIDTH: f32 = 44.0;
pub const ROW_HEIGHT: Size = Size::Row;

pub fn next_sort(current: Option<DatabaseViewSort>, field_id: Uuid) -> Option<DatabaseViewSort> {
    match current {
        Some(sort) if sort.field_id == field_id => match sort.direction {
            SortDirection::Ascending => Some(DatabaseViewSort {
                field_id,
                direction: SortDirection::Descending,
            }),
            SortDirection::Descending => None,
        },
        _ => Some(DatabaseViewSort {
            field_id,
            direction: SortDirection::Ascending,
        }),
    }
}

/// The rows a view shows, in order, each by its place among `rows`: those past the end are the
/// blank rows a new one is started in.
pub fn display_rows(
    rows: &[Rc<DatabaseRow>],
    selected: Option<usize>,
    sort: Option<DatabaseViewSort>,
    filters: &[ViewFilter],
    fields: &[DatabaseField],
    labels: &BlockLabels,
) -> Vec<usize> {
    let mut display: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| filters.iter().all(|filter| filter.matches(row, fields)))
        .map(|(index, _)| index)
        .collect();
    if let Some(sorted) = sorted_by(sort, fields) {
        display
            .sort_by(|a, b| display_order((&rows[*a], *a), (&rows[*b], *b), Some(sorted), labels));
    }
    display.extend((0..extra_row_count(rows.len(), selected)).map(|offset| rows.len() + offset));
    display
}

pub fn sorted_by(
    sort: Option<DatabaseViewSort>,
    fields: &[DatabaseField],
) -> Option<(DatabaseViewSort, &DatabaseField)> {
    let sort = sort?;
    Some((sort, fields.iter().find(|field| field.id == sort.field_id)?))
}

pub fn display_order(
    (a, a_index): (&DatabaseRow, usize),
    (b, b_index): (&DatabaseRow, usize),
    sorted: Option<(DatabaseViewSort, &DatabaseField)>,
    labels: &BlockLabels,
) -> Ordering {
    sorted
        .map_or(Ordering::Equal, |(sort, field)| {
            compare_sorted_rows(a, b, sort, field, labels)
        })
        .then(a_index.cmp(&b_index))
}

pub fn extra_row_count(len: usize, selected: Option<usize>) -> usize {
    match selected {
        Some(selected) if selected >= len => (selected - len + 2).max(1),
        _ => 1,
    }
}

fn compare_sorted_rows(
    a: &DatabaseRow,
    b: &DatabaseRow,
    sort: DatabaseViewSort,
    field: &DatabaseField,
    labels: &BlockLabels,
) -> Ordering {
    let ordering = match (a.value(sort.field_id), b.value(sort.field_id)) {
        (Some(a), Some(b)) => compare_database_values(a, b, field, labels),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    match sort.direction {
        SortDirection::Ascending => ordering,
        SortDirection::Descending => ordering.reverse(),
    }
}

pub fn compare_database_values(
    a: &DatabaseValue,
    b: &DatabaseValue,
    field: &DatabaseField,
    labels: &BlockLabels,
) -> Ordering {
    match (a, b) {
        (DatabaseValue::String(a), DatabaseValue::String(b)) => a.cmp(b),
        (DatabaseValue::Number(a), DatabaseValue::Number(b)) => {
            a.partial_cmp(b).unwrap_or(Ordering::Equal)
        }
        (DatabaseValue::Enum(a), DatabaseValue::Enum(b)) => {
            let index = |id: Uuid| field.enum_options.iter().position(|option| option.id == id);
            match (index(*a), index(*b)) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
        }
        (DatabaseValue::Boolean(a), DatabaseValue::Boolean(b)) => a.cmp(b),
        (DatabaseValue::Color(a), DatabaseValue::Color(b)) => {
            [a.red, a.green, a.blue, a.alpha].cmp(&[b.red, b.green, b.blue, b.alpha])
        }
        (DatabaseValue::Datetime(a), DatabaseValue::Datetime(b)) => a.cmp(b),
        (DatabaseValue::Block(a), DatabaseValue::Block(b)) => {
            block_reference_text(a, &labels.blocks)
                .cmp(&block_reference_text(b, &labels.blocks))
                .then_with(|| a.cmp(b))
        }
        (DatabaseValue::Relation(a), DatabaseValue::Relation(b)) => labels
            .row(a)
            .to_lowercase()
            .cmp(&labels.row(b).to_lowercase())
            .then_with(|| a.cmp(b)),
        _ => Ordering::Equal,
    }
}

pub fn column_width(field_type: DatabaseFieldType) -> f32 {
    match field_type {
        DatabaseFieldType::String
        | DatabaseFieldType::Enum
        | DatabaseFieldType::Block
        | DatabaseFieldType::Relation
        | DatabaseFieldType::Datetime => 180.0,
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
