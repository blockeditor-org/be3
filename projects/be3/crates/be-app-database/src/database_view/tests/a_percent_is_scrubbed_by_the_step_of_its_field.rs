use super::*;
use be_type_database::style::{NumberFormat, NumberKind, StylePart};

/// A step is set in the number itself. Where none is, a percent goes by one in the hundred.
#[test]
fn a_percent_is_scrubbed_by_the_step_of_its_field() {
    for (step, scrubbed) in [(None, 0.6), (Some(0.05), 1.0)] {
        let mut fixture = viewed(&[("Share", DatabaseFieldType::Number)]);
        let share = fixture.fields[0];
        fixture.set(0, share, DatabaseValue::Number(0.5));
        let percent = NumberFormat::of(NumberKind::Percent);
        fixture.edit(&SchemaField::set_style(share, &StylePart::Number(percent)));
        fixture.edit(&SchemaField::set_step(share, step));
        fixture.settle();
        fixture
            .harness
            .click(format!("database-view.cell.0.{share}"));
        fixture.settle();
        let middle = fixture.harness.rect_of("number.text").center();
        fixture.harness.drag(middle, middle + Vec2::new(10.0, 0.0));
        fixture.settle();
        let held = fixture.database().rows[0].value(share).cloned();
        assert_eq!(held, Some(DatabaseValue::Number(scrubbed)));
    }
}
