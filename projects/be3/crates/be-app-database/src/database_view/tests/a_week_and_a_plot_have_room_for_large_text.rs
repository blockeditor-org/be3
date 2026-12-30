use be_sdk_beui::beui::datetime::Date;

use super::*;

#[test]
fn a_week_and_a_plot_have_room_for_large_text() {
    let mut fixture = editor(&[
        ("Name", DatabaseFieldType::String),
        ("Starts", DatabaseFieldType::LocalDateTime),
        ("Hours", DatabaseFieldType::Number),
    ]);
    let (name, starts, hours) = (fixture.fields[0], fixture.fields[1], fixture.fields[2]);
    let day = Date::new(2026, 3, 4).days() * 24 * 60;
    fixture.set(0, name, DatabaseValue::String("Standup".into()));
    fixture.set(0, starts, DatabaseValue::LocalDateTime(day + 60));
    for (row, value) in [1.0, 1200.0].into_iter().enumerate() {
        fixture.set(row, hours, DatabaseValue::Number(value));
    }
    fixture.edit(&DatabaseView::set_calendar_start(
        Database::VIEW_ID,
        Some(starts.into()),
    ));
    fixture.edit(&DatabaseView::set_scatter_x(
        Database::VIEW_ID,
        Some(hours.into()),
    ));
    fixture.edit(&DatabaseView::set_scatter_y(
        Database::VIEW_ID,
        Some(hours.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Calendar,
    ));
    fixture.harness.body_text(24.0);
    fixture.settle();
    fixture.harness.click("database-view.calendar.layout");
    fixture.settle();
    let event = format!("database-view.calendar.event.{}", fixture.row(0));
    assert!(
        fixture.harness.rect_of(&event).height() >= 24.0,
        "an event with no end holds its name"
    );
    fixture.harness.snapshot("a_week_has_room_for_large_text");

    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Scatter,
    ));
    fixture.settle();
    fixture.harness.snapshot("a_plot_has_room_for_large_text");
}
