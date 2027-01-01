use std::cmp::Ordering;

use be_lib_datetime::{Date, DateTime};
use uuid::Uuid;

/// What a cell holds or a formula comes to.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    #[default]
    Blank,
    Number(f64),
    Text(String),
    Bool(bool),
    /// The days since 1970-01-01.
    Date(i64),
    /// The minutes since 1970-01-01 00:00.
    Time(i64),
    /// A choice, a row or a block, which reads as its name.
    Named {
        id: Uuid,
        name: String,
    },
    Error(Error),
}

/// Why a formula comes to nothing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// Something is missing: an operand, an argument or a `)`.
    Incomplete,
    Syntax,
    /// A word that named nothing when it was typed, or a function this build doesn't know. Nothing
    /// of the formula is worked out, as a later build may know the function.
    Name(String),
    /// Longer than `MAX_LENGTH` or nested deeper than `MAX_DEPTH`.
    Limit,
    /// What it refers to was deleted.
    Gone(Gone),
    /// Many values where one belongs.
    Many,
    /// Two lists that don't pair up.
    Size,
    /// A value of another kind than belongs there.
    Kind,
    /// Too large a number, or none.
    Number,
    Zero,
    /// It depends on itself.
    Loop,
    /// `LOOKUP` found nothing.
    Missing,
    /// A cell only a newer build reads, or a damaged one.
    Unread,
    /// The table is not here yet.
    Loading,
    /// This person may not read the table.
    Denied,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gone {
    Table,
    Column,
    Row,
    Choice,
    /// A word `#REF` says so, and no longer what it was: it was past the edge of the table in a
    /// copy, or gone when someone changed the formula.
    Word,
}

impl Error {
    /// What a cell shows.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Incomplete => "#INCOMPLETE",
            Self::Syntax => "#SYNTAX",
            Self::Name(_) => "#NAME",
            Self::Limit => "#LIMIT",
            Self::Gone(_) => "#REF",
            Self::Many => "#MANY",
            Self::Size => "#SIZE",
            Self::Kind => "#TEXT",
            Self::Number => "#NUM",
            Self::Zero => "#DIV/0",
            Self::Loop => "#LOOP",
            Self::Missing => "#NONE",
            Self::Unread => "#UNREAD",
            Self::Loading => "#LOADING",
            Self::Denied => "#ACCESS",
        }
    }

    pub fn message(&self) -> String {
        let said = match self {
            Self::Incomplete => "Something is missing from this formula.",
            Self::Syntax => "This formula can't be read.",
            Self::Name(word) => return format!("Nothing here is called “{word}”."),
            Self::Limit => "This formula is too long or nested too deep.",
            Self::Gone(Gone::Table) => "The table it names was deleted.",
            Self::Gone(Gone::Column) => "The column it names was deleted.",
            Self::Gone(Gone::Row) => "The row it names was deleted.",
            Self::Gone(Gone::Choice) => "The choice it names was deleted.",
            Self::Gone(Gone::Word) => "What it named is gone, or past the edge of the table.",
            Self::Many => "It comes to many values, and a cell holds one.",
            Self::Size => "It pairs up lists of different lengths.",
            Self::Kind => "It works with something that is not the kind of value it needs.",
            Self::Number => "The number is too large, or there is none.",
            Self::Zero => "It divides by zero.",
            Self::Loop => "It depends on itself.",
            Self::Missing => "Nothing was found.",
            Self::Unread => "It uses a cell that this version of the app can't read.",
            Self::Loading => "The table it names is still loading.",
            Self::Denied => "You don't have access to the table it names.",
        };
        said.to_owned()
    }

    /// Whether `IFERROR` puts something in its place, be the error its own or that of a cell it
    /// reads. Not for what this build can't read, as another build may, and would come to something
    /// else; nor for what holds on this device or for this person alone, as a total would be wrong
    /// here and say nothing of it.
    pub(crate) fn is_caught(&self) -> bool {
        match self {
            Self::Incomplete | Self::Syntax | Self::Name(_) | Self::Limit => false,
            Self::Unread | Self::Loading | Self::Denied => false,
            Self::Gone(_)
            | Self::Many
            | Self::Size
            | Self::Kind
            | Self::Number
            | Self::Zero
            | Self::Loop
            | Self::Missing => true,
        }
    }
}

/// The days of years 1 to 9999.
const DAYS: std::ops::RangeInclusive<f64> = -719_162.0..=2_932_896.0;
const DAY_MINUTES: i64 = 24 * 60;

/// As many digits as a number reads with: past those, `0.1 + 0.2` is not `0.3`.
fn to_digits(number: f64) -> f64 {
    format!("{number:.14e}").parse().unwrap_or(number)
}

impl Value {
    pub(crate) fn of_number(number: f64) -> Self {
        match number.is_finite() {
            true => Self::Number(number),
            false => Self::Error(Error::Number),
        }
    }

    pub(crate) fn is_blank(&self) -> bool {
        match self {
            Self::Blank => true,
            Self::Text(text) | Self::Named { name: text, .. } => text.is_empty(),
            _ => false,
        }
    }

    pub(crate) fn error(&self) -> Option<&Error> {
        match self {
            Self::Error(error) => Some(error),
            _ => None,
        }
    }

    /// What it reads as in a text.
    pub fn text(&self) -> String {
        match self {
            Self::Blank => String::new(),
            // Adding zero takes the sign off a negative one.
            Self::Number(number) => (to_digits(*number) + 0.0).to_string(),
            Self::Text(text) | Self::Named { name: text, .. } => text.clone(),
            Self::Bool(true) => "TRUE".to_owned(),
            Self::Bool(false) => "FALSE".to_owned(),
            Self::Date(days) => Date::from_days(*days).iso(),
            Self::Time(minutes) => DateTime::from_minutes(*minutes).iso(),
            Self::Error(error) => error.code().to_owned(),
        }
    }

    /// The number it is to arithmetic: a blank is 0, and a text that reads as a number that one.
    pub(crate) fn number(&self) -> Result<f64, Error> {
        match self {
            Self::Blank => Ok(0.0),
            Self::Number(number) => Ok(*number),
            Self::Bool(held) => Ok(f64::from(u8::from(*held))),
            Self::Text(text) if text.is_empty() => Ok(0.0),
            Self::Text(text) => number_of(text).ok_or(Error::Kind),
            Self::Error(error) => Err(error.clone()),
            Self::Date(_) | Self::Time(_) | Self::Named { .. } => Err(Error::Kind),
        }
    }

    /// The date or time it is, or that a text reads as.
    fn moment(&self) -> Option<Self> {
        match self {
            Self::Date(_) | Self::Time(_) => Some(self.clone()),
            // Only one written out whole, as `1-2-3` is no day of the year 1.
            Self::Text(text) => {
                let date = Date::parse_iso(text).filter(|date| date.iso() == *text);
                let time = DateTime::parse_iso(text).filter(|time| time.iso() == *text);
                let date = date.map(|date| Self::Date(date.days()));
                date.or(time.map(|time| Self::Time(time.to_minutes())))
            }
            _ => None,
        }
    }

    /// The minutes since 1970 of a date or a time, and of a text that reads as one.
    pub(crate) fn minutes(&self) -> Option<i64> {
        match self.moment()? {
            Self::Date(days) => Some(days.saturating_mul(DAY_MINUTES)),
            Self::Time(minutes) => Some(minutes),
            _ => None,
        }
    }

    pub(crate) fn is_moment(&self) -> bool {
        matches!(self, Self::Date(_) | Self::Time(_))
    }

    pub(crate) fn truth(&self) -> Result<bool, Error> {
        match self {
            Self::Blank => Ok(false),
            Self::Bool(held) => Ok(*held),
            Self::Number(number) => Ok(*number != 0.0),
            Self::Error(error) => Err(error.clone()),
            _ => Err(Error::Kind),
        }
    }

    pub(crate) fn month(&self) -> Self {
        self.of_date(|date| f64::from(date.month))
    }

    pub(crate) fn year(&self) -> Self {
        self.of_date(|date| f64::from(date.year))
    }

    fn of_date(&self, of: impl Fn(Date) -> f64) -> Self {
        match self.minutes() {
            Some(minutes) => Self::Number(of(Date::from_days(minutes.div_euclid(DAY_MINUTES)))),
            None if self.is_blank() => Self::Blank,
            None => Self::Error(self.error().cloned().unwrap_or(Error::Kind)),
        }
    }

    /// The date or time `days` after it.
    fn later(&self, days: f64) -> Self {
        let (held, per_day) = match self {
            Self::Date(held) => (*held, 1.0),
            Self::Time(held) => (*held, DAY_MINUTES as f64),
            _ => return Self::Error(Error::Kind),
        };
        let moved = held as f64 + days * per_day;
        let moved = match self {
            Self::Date(_) => moved.floor(),
            _ => moved.round(),
        };
        if !DAYS.contains(&(moved / per_day)) {
            return Self::Error(Error::Number);
        }
        match self {
            Self::Date(_) => Self::Date(moved as i64),
            _ => Self::Time(moved as i64),
        }
    }

    pub(crate) fn plus(&self, other: &Self) -> Self {
        let (moment, number) = match (self.moment(), other.moment()) {
            (None, None) => return arithmetic(self, other, |a, b| a + b),
            (Some(moment), None) => (moment, other),
            (None, Some(moment)) => (moment, self),
            (Some(_), Some(_)) => return Self::Error(Error::Kind),
        };
        match number.number() {
            Ok(days) => moment.later(days),
            Err(error) => Self::Error(error),
        }
    }

    /// Of two dates, the days between them: none if the first is blank.
    pub(crate) fn minus(&self, other: &Self) -> Self {
        let Some(moment) = self.moment() else {
            if self.is_blank() && other.moment().is_some() {
                return Self::Blank;
            }
            return arithmetic(self, other, |a, b| a - b);
        };
        if other.moment().is_some() {
            return days_between(other, self);
        }
        match other.number() {
            Ok(days) => moment.later(-days),
            Err(error) => Self::Error(error),
        }
    }

    /// Whatever the case of a text. A choice is its name, as two tables that have the same one have
    /// it by ids of their own.
    pub(crate) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Named { id: a, .. }, Self::Named { id: b, .. }) if a == b => true,
            (
                Self::Text(a) | Self::Named { name: a, .. },
                Self::Text(b) | Self::Named { name: b, .. },
            ) => same_name(a, b),
            (Self::Number(a), Self::Number(b)) => order_numbers(*a, *b) == Ordering::Equal,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            _ if self.is_blank() || other.is_blank() => self.is_blank() && other.is_blank(),
            _ if self.is_moment() || other.is_moment() => {
                let minutes = self.minutes();
                minutes.is_some() && minutes == other.minutes()
            }
            _ => false,
        }
    }

    /// Which comes first, of two that compare: texts, dates, or what reads as a number.
    pub(crate) fn order(&self, other: &Self) -> Result<Ordering, Error> {
        if let Some(error) = self.error().or(other.error()) {
            return Err(error.clone());
        }
        let text = |value: &Self| match value {
            Self::Text(text) | Self::Named { name: text, .. } => Some(text.to_lowercase()),
            Self::Blank => Some(String::new()),
            _ => None,
        };
        if self.is_moment() || other.is_moment() {
            let both = self.minutes().zip(other.minutes());
            return both.map(|(a, b)| a.cmp(&b)).ok_or(Error::Kind);
        }
        if let Some((a, b)) = text(self).zip(text(other)) {
            return Ok(a.cmp(&b));
        }
        Ok(order_numbers(self.number()?, other.number()?))
    }
}

pub(crate) fn arithmetic(a: &Value, b: &Value, of: impl Fn(f64, f64) -> f64) -> Value {
    match a.number().and_then(|a| Ok((a, b.number()?))) {
        Ok((a, b)) => Value::of_number(of(a, b)),
        Err(error) => Value::Error(error),
    }
}

pub(crate) fn days_between(from: &Value, to: &Value) -> Value {
    if let Some(error) = from.error().or(to.error()) {
        return Value::Error(error.clone());
    }
    if from.is_blank() || to.is_blank() {
        return Value::Blank;
    }
    match from.minutes().zip(to.minutes()) {
        Some((from, to)) => Value::Number((to - from) as f64 / DAY_MINUTES as f64),
        None => Value::Error(Error::Kind),
    }
}

/// Halves go away from zero, of the number as it reads: 1.005 to two places is 1.01.
pub(crate) fn rounded(number: f64, places: f64) -> f64 {
    let scale = 10f64.powi(places.clamp(-300.0, 300.0) as i32);
    let scaled = number * scale;
    match scaled.is_finite() && scale != 0.0 {
        true => to_digits(scaled).round() / scale,
        false => number,
    }
}

fn order_numbers(a: f64, b: f64) -> Ordering {
    match (a - b).abs() <= a.abs().max(b.abs()) * 5e-15 {
        true => Ordering::Equal,
        false => a.total_cmp(&b),
    }
}

/// The number a text reads as: digits with a sign, a point and an exponent, and no more.
pub(crate) fn number_of(text: &str) -> Option<f64> {
    let text = text.trim();
    let plain = text
        .chars()
        .all(|character| matches!(character, '0'..='9' | '+' | '-' | '.' | 'e' | 'E'));
    let number: f64 = text.parse().ok().filter(|_| plain)?;
    number.is_finite().then_some(number)
}

pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}
