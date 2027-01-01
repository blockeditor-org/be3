//! How a number is written in a cell, and read from what is typed.

use be_type_database::style::{NumberFormat, NumberKind};

/// A currency that is offered, or read where it is typed. One that isn't stands by its code.
pub struct Currency {
    /// Its ISO 4217 code.
    pub code: &'static str,
    pub name: &'static str,
    symbol: &'static str,
    decimals: u8,
}

const fn currency(
    code: &'static str,
    name: &'static str,
    symbol: &'static str,
    decimals: u8,
) -> Currency {
    Currency {
        code,
        name,
        symbol,
        decimals,
    }
}

pub const CURRENCIES: [Currency; 12] = [
    currency("EUR", "Euro", "€", 2),
    currency("USD", "US dollar", "$", 2),
    currency("GBP", "Pound sterling", "£", 2),
    currency("JPY", "Japanese yen", "¥", 0),
    currency("AUD", "Australian dollar", "A$", 2),
    currency("CAD", "Canadian dollar", "CA$", 2),
    currency("CHF", "Swiss franc", "CHF ", 2),
    currency("CNY", "Chinese yuan", "CN¥", 2),
    currency("DKK", "Danish krone", "DKK ", 2),
    currency("NOK", "Norwegian krone", "NOK ", 2),
    currency("PLN", "Polish zloty", "PLN ", 2),
    currency("SEK", "Swedish krona", "SEK ", 2),
];

/// The most digits that are written after a point.
pub const MOST_DECIMALS: u8 = 20;

impl Currency {
    fn of(code: &str) -> Option<&'static Self> {
        CURRENCIES.iter().find(|currency| currency.code == code)
    }
}

/// `number` as `format` has it written.
pub fn number_text(number: f64, format: &NumberFormat) -> String {
    let (number, usual, before, after) = match &format.kind {
        NumberKind::Later(_) => return number.to_string(),
        NumberKind::Plain => (number, None, String::new(), ""),
        NumberKind::Percent => (scaled(&number.to_string(), 2), None, String::new(), "%"),
        NumberKind::Currency(code) => {
            let known = Currency::of(code);
            let symbol = known.map_or_else(|| format!("{code} "), |known| known.symbol.to_owned());
            (number, known.map(|known| known.decimals), symbol, "")
        }
    };
    let digits = match format.decimals.or(usual) {
        Some(decimals) => {
            let decimals = usize::from(decimals.min(MOST_DECIMALS));
            rounded(&number.abs().to_string(), decimals)
        }
        None => number.abs().to_string(),
    };
    let (whole, rest) = digits.split_at(digits.find('.').unwrap_or(digits.len()));
    let whole = match format.grouped && number.is_finite() {
        true => grouped(whole),
        false => whole.to_owned(),
    };
    // What is rounded to nothing has no sign.
    let nothing = digits.bytes().all(|digit| matches!(digit, b'0' | b'.'));
    let sign = if number < 0.0 && !nothing { "-" } else { "" };
    format!("{sign}{before}{whole}{rest}{after}")
}

/// A number written in digits with this many after its point. A half goes up, by the digits that
/// are written: 1.005 is 1.01, though the number held is a little less.
fn rounded(digits: &str, decimals: usize) -> String {
    let (whole, rest) = digits.split_once('.').unwrap_or((digits, ""));
    if !whole.bytes().all(|digit| digit.is_ascii_digit()) {
        return digits.to_owned();
    }
    let up = rest
        .as_bytes()
        .get(decimals)
        .is_some_and(|digit| *digit >= b'5');
    let kept = rest.bytes().chain(std::iter::repeat(b'0')).take(decimals);
    let mut kept: Vec<u8> = whole.bytes().chain(kept).collect();
    if up {
        let nines = kept
            .iter()
            .rev()
            .take_while(|digit| **digit == b'9')
            .count();
        let at = kept.len() - nines;
        let (before, nines) = kept.split_at_mut(at);
        nines.fill(b'0');
        match before.last_mut() {
            Some(digit) => *digit += 1,
            None => kept.insert(0, b'1'),
        }
    }
    let point = kept.len() - decimals;
    let mut text: String = kept.into_iter().map(char::from).collect();
    if decimals > 0 {
        text.insert(point, '.');
    }
    text
}

fn grouped(whole: &str) -> String {
    let mut text = String::new();
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// A number written in digits with its point moved, which a product would leave a little off
/// (0.07 × 100).
fn scaled(digits: &str, places: i32) -> f64 {
    let moved = format!("{digits}e{places}").parse();
    moved.unwrap_or_else(|_| digits.parse::<f64>().unwrap_or(f64::NAN) * 10f64.powi(places))
}

/// The number as it is typed in a cell of this format: with all its digits, and its `%`.
pub fn typed_number(number: f64, format: &NumberFormat) -> String {
    let kind = match &format.kind {
        NumberKind::Percent => NumberKind::Percent,
        _ => NumberKind::Plain,
    };
    let all = NumberFormat {
        kind,
        ..NumberFormat::default()
    };
    number_text(number, &all)
}

/// The number that `text` typed in a cell of this format is, and the format it was typed in where
/// that is another.
pub fn read_number(text: &str, format: &NumberFormat) -> Option<(f64, Option<NumberFormat>)> {
    let (sign, text) = signed(text.trim());
    let percent = text
        .strip_suffix('%')
        .map(|text| (text, NumberKind::Percent));
    let amounts = CURRENCIES.iter().flat_map(|currency| {
        let marks = [currency.code, currency.symbol.trim_end()].into_iter();
        let texts = marks.flat_map(|mark| [text.strip_prefix(mark), text.strip_suffix(mark)]);
        let kind = NumberKind::Currency(currency.code.to_owned());
        texts.flatten().map(move |text| (text, kind.clone()))
    });
    let marked = percent.into_iter().chain(amounts);
    let marked = marked.map(|(text, kind)| (text, Some(kind)));
    std::iter::once((text, None))
        .chain(marked)
        .find_map(|(text, kind)| {
            let (own_sign, text) = signed(text.trim());
            let digits = plain(text).filter(|_| sign.is_none() || own_sign.is_none())?;
            let number = match kind.as_ref().unwrap_or(&format.kind) {
                NumberKind::Percent => scaled(&digits, -2),
                _ => digits.parse().ok()?,
            };
            let number = number * sign.or(own_sign).unwrap_or(1.0);
            let other = kind.filter(|kind| *kind != format.kind);
            let read = (number, other.map(NumberFormat::of));
            number.is_finite().then_some(read)
        })
}

/// The sign that `text` begins with, if any, and the rest.
fn signed(text: &str) -> (Option<f64>, &str) {
    let signs = [('-', -1.0), ('−', -1.0), ('+', 1.0)];
    let mut signs = signs.into_iter();
    let found = signs.find_map(|(mark, sign)| Some((sign, text.strip_prefix(mark)?)));
    match found {
        Some((sign, rest)) => (Some(sign), rest.trim_start()),
        None => (None, text),
    }
}

/// The number without the commas that set its thousands apart. None where it is no number, or has
/// commas that do anything else.
fn plain(text: &str) -> Option<String> {
    let (whole, rest) = text.split_at(text.find('.').unwrap_or(text.len()));
    let mut groups = whole.split(',');
    let apart = groups
        .next()
        .is_some_and(|first| (1..=3).contains(&first.len()))
        && groups.clone().count() > 0
        && groups.all(|group| group.len() == 3);
    let digits = match apart {
        true => whole.replace(',', "") + rest,
        false => text.to_owned(),
    };
    let begins = digits.starts_with(|first: char| first.is_ascii_digit() || first == '.');
    (begins && digits.parse::<f64>().is_ok()).then_some(digits)
}
