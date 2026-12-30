use std::collections::{BTreeMap, BTreeSet, HashMap};

use be_block_content::be_block_model::BlockRef;
use be_block_content::unread;
use be_type_database::{
    database::{CellValue, DatabaseColor, DatabaseRow, DatabaseValue, RowRef, short_id},
    database_schema::{DatabaseField, DatabaseFieldType, DatabaseNumberScale},
    formula::{CellPlace, Formula, FormulaPiece},
    style::{NumberFormat, NumberKind},
};
use uuid::Uuid;

use be_lib_datetime::{Date, DateTime};
use be_sdk_ui::BlockLabel;

#[derive(Debug, PartialEq)]
pub struct DatabaseValueChange {
    pub field_id: Uuid,
    pub value: Option<CellValue>,
    pub continuous: bool,
}

#[derive(Clone, Default, PartialEq)]
pub struct ValueLabels {
    pub blocks: HashMap<Uuid, BlockLabel>,
    pub rows: BTreeMap<RowRef, String>,
    pub unreachable: BTreeSet<Uuid>,
    /// The names of the fields a formula may name.
    pub fields: BTreeMap<Uuid, String>,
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

pub fn cell_text(row: &DatabaseRow, field: &DatabaseField, labels: &ValueLabels) -> String {
    match row.cell(field) {
        Some(CellValue::Value(DatabaseValue::Number(number))) => {
            let format = row.style(field).number;
            format.map_or_else(|| number.to_string(), |format| number_text(number, &format))
        }
        Some(cell) => shown_text(&cell, field, labels),
        None => row
            .misread(field.id)
            .map_or_else(String::new, |misread| unread(misread).to_owned()),
    }
}

pub fn shown_text(cell: &CellValue, field: &DatabaseField, labels: &ValueLabels) -> String {
    match cell {
        CellValue::Value(value) => database_value_text(value, field, labels),
        CellValue::Formula(formula) => formula_text(formula, labels),
        CellValue::Links(links) => {
            let links = links.iter().map(|link| labels.row(link));
            links.collect::<Vec<String>>().join(", ")
        }
    }
}

pub fn database_value_text(
    value: &DatabaseValue,
    field: &DatabaseField,
    labels: &ValueLabels,
) -> String {
    match value {
        DatabaseValue::String(value) => value.clone(),
        DatabaseValue::Number(value) => value.to_string(),
        DatabaseValue::Enum(id) => field
            .enum_options
            .iter()
            .find(|option| option.id == *id)
            .map_or_else(|| "Deleted choice".to_owned(), |option| option.name.clone()),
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

/// `formula` as it is read, with the names of what it refers to.
fn formula_text(formula: &Formula, labels: &ValueLabels) -> String {
    let of = |table: &Option<BlockRef>| {
        table.map_or_else(String::new, |table| {
            let name = labels.blocks.get(&Uuid::from(table));
            let name = name.map_or("another table", |label| label.name.as_str());
            format!("{name}.")
        })
    };
    let named = |field: &Uuid| {
        let name = labels.fields.get(field);
        name.map_or("a field", String::as_str)
    };
    let cell = |table: &Option<BlockRef>, at: &CellPlace| {
        let database = table.map(Uuid::from).unwrap_or_default();
        let row = RowRef {
            database,
            row: at.row,
        };
        format!("{} of {}", named(&at.field), labels.row(&row))
    };
    let pieces = formula.pieces.iter().map(|piece| match piece {
        FormulaPiece::Text(text) => text.clone(),
        FormulaPiece::Column(column) => format!("{}{}", of(&column.table), named(&column.field)),
        FormulaPiece::Cell(held) => format!("{}{}", of(&held.table), cell(&held.table, &held.at)),
        FormulaPiece::Range(range) => {
            let [from, to] = [&range.from, &range.to].map(|at| cell(&range.table, at));
            format!("{}{from} to {to}", of(&range.table))
        }
    });
    std::iter::once("=".to_owned()).chain(pieces).collect()
}

fn number_text(number: f64, format: &NumberFormat) -> String {
    let shown = match format.kind {
        // Rounded, as a hundredth is rarely exact.
        NumberKind::Percent => (number * 1e12).round() / 1e10,
        NumberKind::Plain | NumberKind::Currency(_) => number,
    };
    let digits = match format.decimals {
        Some(decimals) => format!("{:.*}", usize::from(decimals), shown.abs()),
        None => shown.abs().to_string(),
    };
    let (whole, rest) = digits.split_at(digits.find('.').unwrap_or(digits.len()));
    let mut text = String::new();
    let digit = |digit: u8| digit.is_ascii_digit() && digit != b'0';
    if shown < 0.0 && digits.bytes().any(digit) {
        text.push('-');
    }
    for (at, digit) in whole.chars().enumerate() {
        if format.grouped && at > 0 && (whole.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text.push_str(rest);
    match &format.kind {
        NumberKind::Plain => text,
        NumberKind::Percent => text + "%",
        NumberKind::Currency(code) => format!("{text} {code}"),
    }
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
            let mut value = value.parse::<f64>().ok()?;
            if !value.is_finite()
                || (field.number_options.scale == DatabaseNumberScale::Logarithmic && value <= 0.0)
            {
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
        DatabaseFieldType::Enum => field
            .enum_options
            .iter()
            .find(|option| option.name == value)
            .map(|option| DatabaseValue::Enum(option.id)),
        DatabaseFieldType::Block | DatabaseFieldType::Relation => None,
        DatabaseFieldType::Boolean => value.parse().ok().map(DatabaseValue::Boolean),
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
