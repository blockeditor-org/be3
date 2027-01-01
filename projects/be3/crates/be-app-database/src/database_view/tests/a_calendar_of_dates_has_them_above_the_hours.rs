use be_sdk_beui::beui::datetime::Date;

use super::*;

/// A row on dates runs to the end of the last, and one added on a day has the day alone.
#[test]
fn a_calendar_of_dates_has_them_above_the_hours() {
    let mut fixture = editor(&[
        ("Name", DatabaseFieldType::String),
        ("From", DatabaseFieldType::Date),
        ("To", DatabaseFieldType::Date),
    ]);
    let (name, from, to) = (fixture.fields[0], fixture.fields[1], fixture.fields[2]);
    let day = Date::new(2026, 3, 4).days();
    fixture.set(0, name, DatabaseValue::String("Fair".into()));
    fixture.set(0, from, DatabaseValue::Date(day));
    fixture.set(0, to, DatabaseValue::Date(day + 1));
    fixture.edit(&DatabaseView::set_calendar_start(
        Database::VIEW_ID,
        Some(from.into()),
    ));
    fixture.edit(&DatabaseView::set_calendar_end(
        Database::VIEW_ID,
        Some(to.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Calendar,
    ));
    fixture.settle();

    fixture
        .harness
        .click(format!("database-view.calendar.day.{}", day + 1).as_str());
    fixture.settle();
    let added = fixture.row(1);
    let database = fixture.database();
    let added = database.rows.get(added).unwrap();
    for column in [from, to] {
        assert_eq!(added.value(column), Some(&DatabaseValue::Date(day + 1)));
    }

    // The painting has no short id, which is another at each run.
    fixture.harness.click("dock.tab.row.close");
    fixture.settle();
    // On its middle choice, a week.
    fixture.harness.click("database-view.calendar.layout");
    fixture.settle();
    fixture
        .harness
        .snapshot("a_calendar_of_dates_has_them_above_the_hours");
    fixture
        .harness
        .snapshot_light_and_on_e_paper("a_week_of_a_calendar");
}
