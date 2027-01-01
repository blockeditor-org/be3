use be_type_database::style::NumberKind;

use super::*;

/// A sign, a percent or commas say what the number is, and how its cell writes numbers. What they
/// don't make a number of stays text.
#[test]
fn a_number_typed_as_it_is_written_is_read_again() {
    let plain = NumberFormat::default();
    let percent = NumberFormat::of(NumberKind::Percent);
    let euro = NumberFormat::of(NumberKind::Currency("EUR".to_owned()));
    let dollar = NumberFormat::of(NumberKind::Currency("USD".to_owned()));
    for (text, held, number, format) in [
        ("1,234.5", &plain, 1234.5, None),
        ("7%", &plain, 0.07, Some(&percent)),
        ("7", &percent, 0.07, None),
        ("-7 %", &percent, -0.07, None),
        ("€1,234.50", &plain, 1234.5, Some(&euro)),
        ("-€5", &euro, -5.0, None),
        ("5 EUR", &percent, 5.0, Some(&euro)),
        ("$-5", &euro, -5.0, Some(&dollar)),
        ("1e3", &plain, 1000.0, None),
    ] {
        let expected = Some((number, format.cloned()));
        assert_eq!(read_number(text, held), expected, "{text}");
    }
    for text in [
        "1,5", ",123", "12,34", "--5", "-€-5", "5%%", "€5%", "%", "nan", "infinity",
    ] {
        assert_eq!(read_number(text, &plain), None, "{text}");
    }
    for number in [0.07, 0.1 + 0.2, -1e-7, 1234.5] {
        for format in [&plain, &percent, &euro] {
            let typed = typed_number(number, format);
            assert_eq!(read_number(&typed, format), Some((number, None)), "{typed}");
        }
    }
}
