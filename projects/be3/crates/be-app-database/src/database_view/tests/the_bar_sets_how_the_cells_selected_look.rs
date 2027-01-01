use super::*;
use be_type_database::database_schema::ChoiceColor;
use be_type_database::style::{CellAlign, CellStyle, NumberFormat, NumberKind};

#[test]
fn the_bar_sets_how_the_cells_selected_look() {
    let mut fixture = editor(&[("Cost", DatabaseFieldType::Number)]);
    let cost = fixture.fields[0];
    fixture.set(0, cost, DatabaseValue::Number(1234.5));
    fixture.run();
    let style = |fixture: &Fixture| {
        let table = fixture.database();
        table.rows[0].style(&table.fields()[0])
    };
    let press = |fixture: &mut Fixture, parts: &[&str]| {
        for part in parts {
            fixture.harness.click(format!("database-view.style.{part}"));
            fixture.run();
        }
    };
    fixture.harness.snapshot("nothing_to_style");
    fixture
        .harness
        .click(format!("database-view.cell.0.{cost}"));
    fixture.run();
    press(&mut fixture, &["bold"]);
    press(&mut fixture, &["align", "align.center"]);
    press(&mut fixture, &["highlight", "highlight.yellow"]);
    press(
        &mut fixture,
        &["number", "number.currency", "number.currency.USD"],
    );
    press(&mut fixture, &["number", "number.fewer"]);
    fixture.harness.snapshot("number_formats");
    let dollars = NumberFormat {
        decimals: Some(1),
        ..NumberFormat::of(NumberKind::Currency("USD".to_owned()))
    };
    assert_eq!(
        style(&fixture),
        CellStyle {
            bold: true,
            align: CellAlign::Center,
            highlight: Some(ChoiceColor::Yellow),
            number: dollars,
            ..CellStyle::default()
        }
    );
    fixture
        .harness
        .key(Key::Escape, be_sdk_beui::beui::Modifiers::NONE);
    fixture.run();
    fixture.harness.set_size(Vec2::new(390.0, 700.0));
    fixture.run();
    fixture.harness.snapshot("on_a_phone");
}
