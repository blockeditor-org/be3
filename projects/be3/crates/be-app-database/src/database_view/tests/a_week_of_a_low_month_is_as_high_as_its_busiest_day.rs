use be_sdk_beui::beui::Vec2;
use be_sdk_beui::beui::datetime::Date;

use super::*;

#[test]
fn a_week_of_a_low_month_is_as_high_as_its_busiest_day() {
    let mut fixture = editor(&[
        ("Name", DatabaseFieldType::String),
        ("Starts", DatabaseFieldType::LocalDateTime),
    ]);
    let (name, starts) = (fixture.fields[0], fixture.fields[1]);
    let day = Date::new(2026, 3, 11).days();
    let titles = ["Standup", "Review", "Lunch", "Planning", "Dinner"];
    for (row, title) in titles.iter().enumerate() {
        fixture.set(row, name, DatabaseValue::String((*title).into()));
        let at = (day * 24 + 9 + row as i64) * 60;
        fixture.set(row, starts, DatabaseValue::LocalDateTime(at));
    }
    fixture.edit(&DatabaseView::set_calendar_start(
        Database::VIEW_ID,
        Some(starts.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Calendar,
    ));
    fixture.harness.set_size(Vec2::new(900.0, 420.0));
    fixture.settle();

    let last = format!("database-view.calendar.event.{}", fixture.row(2));
    let last = fixture.harness.rect_of(&last);
    let below = format!("database-view.calendar.day.{}", day + 7);
    let below = fixture.harness.rect_of(&below);
    assert!(
        last.bottom() < below.top(),
        "a busy week ends above the next: {last:?} over {below:?}"
    );
    fixture
        .harness
        .snapshot("a_week_of_a_low_month_is_as_high_as_its_busiest_day");
}
