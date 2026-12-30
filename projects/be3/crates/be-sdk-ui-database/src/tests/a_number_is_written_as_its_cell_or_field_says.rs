use be_type_database::style::CellStyle;

use super::*;

#[test]
fn a_number_is_written_as_its_cell_or_field_says() {
    let mut field = field(DatabaseFieldType::Number);
    let mut row = DatabaseRow::default();
    let mut shown = |number: f64, own: Option<NumberFormat>, fields: Option<NumberFormat>| {
        let style = |number| CellStyle {
            number,
            ..CellStyle::default()
        };
        field.style = style(fields);
        let value = DatabaseValue::Number(number);
        row.values = [(field.id, value.into())].into_iter().collect();
        row.styles = [(field.id, style(own))].into_iter().collect();
        cell_text(&row, &field, &ValueLabels::new())
    };
    let format = |kind, decimals, grouped| {
        Some(NumberFormat {
            kind,
            decimals,
            grouped,
            ..NumberFormat::default()
        })
    };
    let euros = || format(NumberKind::Currency("EUR".into()), Some(2), true);
    let percent = || format(NumberKind::Percent, None, false);
    assert_eq!(shown(1234567.5, None, None), "1234567.5");
    assert_eq!(shown(1234567.5, None, euros()), "1,234,567.50 EUR");
    assert_eq!(shown(-999.0, None, euros()), "-999.00 EUR");
    assert_eq!(shown(-0.001, None, euros()), "0.00 EUR");
    assert_eq!(shown(0.07, percent(), euros()), "7%");
}
