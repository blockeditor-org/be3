use super::*;
use be_type_database::database_schema::ChoiceColor;
use be_type_database::style::CellAlign;

#[test]
fn cells_look_as_they_and_their_columns_are_styled() {
    let kinds = [
        ("Item", DatabaseFieldType::String),
        ("Cost", DatabaseFieldType::Number),
        ("Share", DatabaseFieldType::Number),
    ];
    let (mut harness, fields) = table(&kinds);
    let rows: [&[&str]; 4] = [
        &["Rent", "1200", "0.6"],
        &["Food", "450.5", "0.225"],
        &["Refund", "-20", "about 1"],
        &["Total", "1630.5", "1"],
    ];
    fill(&mut harness, &fields, &rows);
    let [item, cost, share] = fields[..] else {
        unreachable!("there are three");
    };
    let percent = NumberFormat::of(NumberKind::Percent);
    for (field, part) in [
        (cost, StylePart::Number(currency("EUR"))),
        (share, StylePart::Number(percent)),
    ] {
        harness.edit::<DatabaseContent>(None, &SchemaField::set_style(field, &part));
    }
    for field in [item, cost, share] {
        let parts = [
            StylePart::Bold(true),
            StylePart::Highlight(Some(ChoiceColor::Yellow)),
        ];
        restyle(&mut harness, 3, field, &parts);
    }
    restyle(&mut harness, 0, item, &[StylePart::Italic(true)]);
    let green = [
        StylePart::Color(Some(ChoiceColor::Green)),
        StylePart::Align(CellAlign::Center),
    ];
    restyle(&mut harness, 2, item, &green);
    harness.snapshot_looks("styled_cells");
}
