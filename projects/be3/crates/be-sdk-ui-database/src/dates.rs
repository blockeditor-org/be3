use be_lib_datetime::{Date, DateTime, HourCycle};
use be_type_database::database::{DatabaseRow, DatabaseValue};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use uuid::Uuid;

/// How many letters of its name a month is written with.
const MONTH_LETTERS: usize = 3;

/// How every view writes a date to somebody whose day it is `today`.
pub fn date_text(date: Date, today: Date) -> String {
    match date.days() - today.days() {
        -1 => return "Yesterday".to_owned(),
        0 => return "Today".to_owned(),
        1 => return "Tomorrow".to_owned(),
        _ => {}
    }
    let month = &date.month_name()[..MONTH_LETTERS];
    match date.year == today.year {
        true => format!("{} {month}", date.day),
        false => format!("{} {month} {}", date.day, date.year),
    }
}

/// As `date_text`, with the time after it.
pub fn moment_text(moment: DateTime, today: Date) -> String {
    let time = moment.time.format(HourCycle::H24);
    format!("{} {time}", date_text(moment.date, today))
}

/// Which date of a table's rows says that one is late.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due {
    starts: Uuid,
    ends: Option<Uuid>,
}

impl Due {
    /// That of a view whose calendar starts rows by `starts`, or by the first date where that names
    /// none, and ends them by `ends`. None in a table whose rows are never done: one that has no
    /// closed choice.
    pub fn of(fields: &[DatabaseField], starts: Option<Uuid>, ends: Option<Uuid>) -> Option<Self> {
        let mut dates = fields.iter().filter(|field| is_date(field));
        let dated = |id: &Uuid| {
            let mut fields = fields.iter();
            fields.any(|field| field.id == *id && is_date(field))
        };
        if !fields.iter().any(DatabaseField::is_staged) {
            return None;
        }
        Some(Self {
            starts: starts
                .filter(dated)
                .or_else(|| dates.next().map(|field| field.id))?,
            ends: ends.filter(dated),
        })
    }

    /// Whether what `row` has in `field` is a date that has passed by `today`, though the row is not
    /// done. Where the row ends on another day, that is the one that must have passed.
    pub fn is_late(
        &self,
        row: &DatabaseRow,
        field: Uuid,
        fields: &[DatabaseField],
        today: Date,
    ) -> bool {
        let day = |field: Uuid| Some(DateTime::from_minutes(row.value(field)?.minutes()?).date);
        let Some(starts) = day(self.starts).filter(|_| field == self.starts) else {
            return false;
        };
        let last = self.ends.and_then(day).unwrap_or(starts);
        let done = |field: &DatabaseField| match row.value(field.id) {
            Some(DatabaseValue::Enum(option)) => field.closes(*option),
            _ => false,
        };
        last.days() < today.days() && !fields.iter().any(done)
    }
}

fn is_date(field: &DatabaseField) -> bool {
    matches!(
        field.field_type,
        DatabaseFieldType::Date | DatabaseFieldType::LocalDateTime
    )
}
