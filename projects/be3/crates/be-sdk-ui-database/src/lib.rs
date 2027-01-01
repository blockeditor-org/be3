use std::collections::{BTreeMap, BTreeSet, HashMap};

use be_block_content::unread;
use be_type_database::{
    database::{CellValue, DatabaseColor, DatabaseRow, DatabaseValue, RowRef, short_id},
    database_schema::{DatabaseField, DatabaseFieldType, DatabaseNumberScale},
    style::{CellStyle, NumberFormat},
};
use uuid::Uuid;

use be_lib_datetime::{Date, DateTime};
use be_sdk_ui::BlockLabel;

mod dates;
mod number;

pub use dates::{Due, date_text, moment_text};
pub use number::{CURRENCIES, MOST_DECIMALS, number_text};
pub use number::{read_number, typed_number};

#[derive(Debug, PartialEq)]
pub struct DatabaseValueChange {
    pub field_id: Uuid,
    pub value: Option<CellValue>,
    pub continuous: bool,
    /// How the cell writes its number from now on, where what was typed says another way.
    pub format: Option<NumberFormat>,
}

#[derive(Clone, Default, PartialEq)]
pub struct ValueLabels {
    pub blocks: HashMap<Uuid, BlockLabel>,
    pub rows: BTreeMap<RowRef, String>,
    pub unreachable: BTreeSet<Uuid>,
}

impl ValueLabels {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn row(&self, link: &RowRef) -> String {
        if self.unreachable.contains(&link.database) {
            return be_sdk_ui::Reach::NoAccess
                .label()
                .unwrap_or_default()
                .to_owned();
        }
        self.rows
            .get(link)
            .cloned()
            .unwrap_or_else(|| short_id("", link.row))
    }

    pub fn rows_of(&self, database: Uuid) -> Vec<(RowRef, String)> {
        let mut rows: Vec<(RowRef, String)> = self
            .rows
            .iter()
            .filter(|(link, _)| link.database == database)
            .map(|(link, label)| (*link, label.clone()))
            .collect();
        rows.sort_by(|a, b| {
            a.1.to_lowercase()
                .cmp(&b.1.to_lowercase())
                .then(a.0.cmp(&b.0))
        });
        rows
    }
}

/// What a cell shows on the day `today`.
pub fn cell_text(
    row: &DatabaseRow,
    field: &DatabaseField,
    labels: &ValueLabels,
    today: Date,
) -> String {
    match row.cell(field) {
        Some(CellValue::Value(DatabaseValue::Number(number))) => {
            number_text(number, &row.style(field).number)
        }
        Some(cell) => shown_text(&cell, field, labels, today),
        None => row
            .misread(field.id)
            .map_or_else(String::new, |misread| unread(misread).to_owned()),
    }
}

/// What `cell` shows, its number as its field has it written.
pub fn shown_text(
    cell: &CellValue,
    field: &DatabaseField,
    labels: &ValueLabels,
    today: Date,
) -> String {
    match cell {
        CellValue::Value(value) => value_text(value, field, labels, today),
        CellValue::Links(links) => links_text(links, labels),
    }
}

fn value_text(
    value: &DatabaseValue,
    field: &DatabaseField,
    labels: &ValueLabels,
    today: Date,
) -> String {
    match value {
        DatabaseValue::Date(days) => date_text(Date::from_days(*days), today),
        DatabaseValue::LocalDateTime(minutes) => {
            moment_text(DateTime::from_minutes(*minutes), today)
        }
        value => database_value_text(value, field, labels),
    }
}

fn links_text(links: &[RowRef], labels: &ValueLabels) -> String {
    let links = links.iter().map(|link| labels.row(link));
    links.collect::<Vec<String>>().join(", ")
}

/// What a cell that looks as `style` says holds, as it is typed there: a number with all its
/// digits, and a date the same on every day. With no style it is the number itself.
pub fn held_text(
    cell: &CellValue,
    field: &DatabaseField,
    style: &CellStyle,
    labels: &ValueLabels,
) -> String {
    match cell {
        CellValue::Value(DatabaseValue::Number(number)) => typed_number(*number, &style.number),
        CellValue::Value(value) => database_value_text(value, field, labels),
        CellValue::Links(links) => links_text(links, labels),
    }
}

/// The text a cell is copied as, which `typed_cell` may read again. None where it shows words that
/// stand for what it holds: a choice since deleted, or rows that can't be reached.
pub fn copied_text(
    cell: &CellValue,
    field: &DatabaseField,
    style: &CellStyle,
    labels: &ValueLabels,
) -> Option<String> {
    let stands = match cell {
        CellValue::Value(DatabaseValue::Enum(id)) => {
            !field.enum_options.iter().any(|option| option.id == *id)
        }
        CellValue::Value(_) => false,
        CellValue::Links(links) => links
            .iter()
            .any(|link| labels.unreachable.contains(&link.database)),
    };
    (!stands).then(|| held_text(cell, field, style, labels))
}

/// A value as it is typed, but a number as its field has it written.
pub fn database_value_text(
    value: &DatabaseValue,
    field: &DatabaseField,
    labels: &ValueLabels,
) -> String {
    match value {
        DatabaseValue::String(value) => value.clone(),
        DatabaseValue::Number(value) => number_text(*value, &field.style.number),
        DatabaseValue::Enum(id) => field
            .enum_options
            .iter()
            .find(|option| option.id == *id)
            .map_or_else(|| GONE_CHOICE.to_owned(), |option| option.name.clone()),
        DatabaseValue::Block(reference) => block_reference_text(reference, &labels.blocks),
        DatabaseValue::Boolean(value) => value.to_string(),
        DatabaseValue::Color(color) => format!(
            "#{:02X}{:02X}{:02X}{:02X}",
            color.red, color.green, color.blue, color.alpha
        ),
        DatabaseValue::Date(days) => Date::from_days(*days).iso(),
        DatabaseValue::LocalDateTime(minutes) => DateTime::from_minutes(*minutes).iso(),
    }
}

/// What a cell shows whose choice was taken out of its field.
const GONE_CHOICE: &str = "Deleted choice";

/// What is wrong with a value that its field does not go with (`DatabaseField::suits`).
pub fn misfit(cell: &CellValue, field: &DatabaseField) -> Option<&'static str> {
    let CellValue::Value(value) = cell else {
        return None;
    };
    if field.suits(value) {
        return None;
    }
    Some(match (field.field_type, value) {
        (DatabaseFieldType::Enum, DatabaseValue::Enum(_)) => "This choice was deleted",
        (DatabaseFieldType::String, _) => "Not text",
        (DatabaseFieldType::Number, _) => "Not a number",
        (DatabaseFieldType::Enum, _) => "Not one of the choices",
        (DatabaseFieldType::Block, _) => "Not a block",
        (DatabaseFieldType::Boolean, _) => "Not true or false",
        (DatabaseFieldType::Color, _) => "Not a color",
        (DatabaseFieldType::Date, _) => "Not a date",
        (DatabaseFieldType::LocalDateTime, _) => "Not a date and time",
        (DatabaseFieldType::Relation, _) => "Not a row",
    })
}

/// What a cell that looks as `style` says holds once `text` is typed or pasted into it: nothing for
/// none, and the text itself where it is no value of the field (`misfit`). With it how its numbers
/// are written, where the text says another way, as `5%` does.
pub fn typed_cell(
    text: &str,
    field: &DatabaseField,
    style: &CellStyle,
    labels: &ValueLabels,
) -> (Option<CellValue>, Option<NumberFormat>) {
    if text.is_empty() {
        return (None, None);
    }
    let (value, format) = match field.field_type {
        DatabaseFieldType::String => (None, None),
        DatabaseFieldType::Relation => {
            (named_rows(text, field, labels).map(CellValue::Links), None)
        }
        DatabaseFieldType::Number => match read_number(text, &style.number) {
            Some((number, format)) => (number_value(number, field).map(CellValue::Value), format),
            None => (None, None),
        },
        _ => (
            parse_cell_value(text.trim(), field).map(CellValue::Value),
            None,
        ),
    };
    match value {
        Some(value) => (Some(value), format),
        None => (Some(DatabaseValue::String(text.to_owned()).into()), None),
    }
}

/// The rows that `text` names by their titles, each the only one with its own.
fn named_rows(text: &str, field: &DatabaseField, labels: &ValueLabels) -> Option<Vec<RowRef>> {
    let database = field.relation_options.database?;
    let named = |title: &str| {
        let rows = labels.rows.iter();
        let mut rows = rows.filter(|(row, held)| row.database == database && *held == title);
        let (row, _) = rows.next()?;
        rows.next().is_none().then_some(*row)
    };
    let one = named(text.trim()).map(|row| vec![row]);
    one.or_else(|| {
        let several = field.relation_options.multiple;
        several.then(|| text.split(", ").map(named).collect())?
    })
}

pub fn block_reference_text(reference: &Uuid, block_labels: &HashMap<Uuid, BlockLabel>) -> String {
    block_labels
        .get(reference)
        .map_or_else(|| reference.to_string(), |label| label.name.clone())
}

pub fn parse_cell_value(value: &str, field: &DatabaseField) -> Option<DatabaseValue> {
    match field.field_type {
        DatabaseFieldType::String => Some(DatabaseValue::String(value.to_owned())),
        DatabaseFieldType::Number => {
            let (number, _) = read_number(value, &NumberFormat::default())?;
            number_value(number, field)
        }
        DatabaseFieldType::Enum => field
            .enum_options
            .iter()
            .find(|option| option.name == value)
            .or_else(|| {
                let value = value.to_lowercase();
                let mut options = field.enum_options.iter();
                options.find(|option| option.name.to_lowercase() == value)
            })
            .map(|option| DatabaseValue::Enum(option.id)),
        DatabaseFieldType::Block | DatabaseFieldType::Relation => None,
        DatabaseFieldType::Boolean => value
            .to_lowercase()
            .parse()
            .ok()
            .map(DatabaseValue::Boolean),
        DatabaseFieldType::Color => {
            let value = value.strip_prefix('#')?;
            if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            let channel = |start| u8::from_str_radix(&value[start..start + 2], 16).ok();
            Some(DatabaseValue::Color(DatabaseColor {
                red: channel(0)?,
                green: channel(2)?,
                blue: channel(4)?,
                alpha: channel(6)?,
            }))
        }
        DatabaseFieldType::Date => {
            Date::parse_iso(value).map(|date| DatabaseValue::Date(date.days()))
        }
        DatabaseFieldType::LocalDateTime => DateTime::parse_iso(value)
            .map(|moment| DatabaseValue::LocalDateTime(moment.to_minutes())),
    }
}

/// The number as the field takes it: within its bounds.
pub fn number_value(mut value: f64, field: &DatabaseField) -> Option<DatabaseValue> {
    if field.number_options.scale == DatabaseNumberScale::Logarithmic && value <= 0.0 {
        return None;
    }
    if let Some(minimum) = field.number_options.minimum {
        value = value.max(minimum);
    }
    if let Some(maximum) = field.number_options.maximum {
        value = value.min(maximum);
    }
    Some(DatabaseValue::Number(value))
}

pub fn field_type_label(field_type: DatabaseFieldType) -> &'static str {
    match field_type {
        DatabaseFieldType::String => "Text",
        DatabaseFieldType::Number => "Number",
        DatabaseFieldType::Enum => "Choice",
        DatabaseFieldType::Block => "Block",
        DatabaseFieldType::Boolean => "Checkbox",
        DatabaseFieldType::Color => "Color",
        DatabaseFieldType::Date => "Date",
        DatabaseFieldType::LocalDateTime => "Date and time",
        DatabaseFieldType::Relation => "Link to rows",
    }
}

#[cfg(test)]
mod tests;
