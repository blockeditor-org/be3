use be_type_database::database::DatabaseRow;
use be_type_database::style::NumberKind;

use super::*;

fn format(kind: NumberKind, decimals: Option<u8>, grouped: bool) -> NumberFormat {
    NumberFormat {
        kind,
        decimals,
        grouped,
        ..NumberFormat::default()
    }
}

#[test]
fn a_number_is_written_as_its_cell_or_its_field_says() {
    let currency = |code: &str| NumberFormat::of(NumberKind::Currency(code.to_owned()));
    for (number, format, written) in [
        (1234.5, NumberFormat::default(), "1234.5"),
        (
            1234567.5,
            format(NumberKind::Plain, None, true),
            "1,234,567.5",
        ),
        (0.07, NumberFormat::of(NumberKind::Percent), "7%"),
        (
            -0.1234,
            format(NumberKind::Percent, Some(1), false),
            "-12.3%",
        ),
        (-1234.5, currency("EUR"), "-€1,234.50"),
        (1234.5, currency("JPY"), "¥1,235"),
        (2.5, format(NumberKind::Plain, Some(0), false), "3"),
        (0.125, format(NumberKind::Plain, Some(2), false), "0.13"),
        (-1.005, format(NumberKind::Plain, Some(2), false), "-1.01"),
        (999.995, currency("EUR"), "€1,000.00"),
        (0.0725, format(NumberKind::Percent, Some(0), false), "7%"),
        (12.0, currency("CHF"), "CHF 12.00"),
        (12.5, currency("XAU"), "XAU 12.5"),
        (-0.001, format(NumberKind::Plain, Some(2), false), "0.00"),
    ] {
        assert_eq!(number_text(number, &format), written);
    }

    let mut cost = field(DatabaseFieldType::Number);
    cost.style.number = currency("EUR");
    let value = DatabaseValue::Number(0.5);
    let mut row = DatabaseRow {
        values: [(cost.id, value)].into_iter().collect(),
        ..DatabaseRow::default()
    };
    assert_eq!(cell_text(&row, &cost, &ValueLabels::new()), "€0.50");
    let percent = NumberFormat::of(NumberKind::Percent);
    row.number = [(cost.id, percent)].into_iter().collect();
    assert_eq!(cell_text(&row, &cost, &ValueLabels::new()), "50%");
}
