use be_sdk_beui::beui::datetime::Date;

use super::*;

#[test]
fn a_calendar_lays_rows_out_by_their_date_and_opens_one_clicked() {
    let mut fixture = editor(&[
        ("Name", DatabaseFieldType::String),
        ("Starts", DatabaseFieldType::LocalDateTime),
        ("Ends", DatabaseFieldType::LocalDateTime),
    ]);
    let (name, starts, ends) = (fixture.fields[0], fixture.fields[1], fixture.fields[2]);
    let day = Date::new(2026, 3, 4).days() * 24;
    fixture.set(0, name, DatabaseValue::String("Standup".into()));
    fixture.set(0, starts, DatabaseValue::LocalDateTime((day + 9) * 60));
    fixture.set(0, ends, DatabaseValue::LocalDateTime((day + 10) * 60));
    fixture.set(1, name, DatabaseValue::String("Review".into()));
    fixture.set(
        1,
        starts,
        DatabaseValue::LocalDateTime((day + 2 * 24 + 14) * 60),
    );
    fixture.set(2, name, DatabaseValue::String("Someday".into()));
    fixture.edit(&DatabaseView::set_calendar_start(
        Database::VIEW_ID,
        Some(starts.into()),
    ));
    fixture.edit(&DatabaseView::set_calendar_end(
        Database::VIEW_ID,
        Some(ends.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Calendar,
    ));
    fixture.settle();

    let event =
        |fixture: &Fixture, row| format!("database-view.calendar.event.{}", fixture.row(row));
    let (first, second, third) = (event(&fixture, 0), event(&fixture, 1), event(&fixture, 2));
    let standup = fixture.harness.rect_of(&first);
    let review = fixture.harness.rect_of(&second);
    assert!(standup.left() < review.left(), "each row sits on its day");
    assert!(
        !fixture.harness.shown(&third),
        "a row without a date is left out"
    );

    fixture.harness.click(&second);
    fixture.settle();

    assert!(fixture.harness.shown("dock.tab.row.close"));
    fixture
        .harness
        .snapshot("a_calendar_lays_rows_out_by_their_date_and_opens_one_clicked");
    fixture.harness.click("dock.tab.row.close");
    fixture.settle();
    fixture
        .harness
        .snapshot_light_and_on_e_paper("a_month_of_a_calendar");
}
