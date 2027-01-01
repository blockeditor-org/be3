use be_sdk_beui::Preferences;
use be_sdk_beui::beui::datetime::Date;
use be_sdk_beui::beui::styled::ThemeKind;

use super::*;

#[test]
fn what_is_chosen_in_a_table_or_a_calendar_is_black_on_e_paper() {
    let mut fixture = editor(&[
        ("Name", DatabaseFieldType::String),
        ("Starts", DatabaseFieldType::LocalDateTime),
    ]);
    fixture.harness.set_preferences(Preferences {
        theme: ThemeKind::EPaper,
        ..Preferences::default()
    });
    let (name, starts) = (fixture.fields[0], fixture.fields[1]);
    let day = Date::new(2026, 3, 4).days();
    for (row, (title, days)) in [("Standup", 0), ("Review", 2)].into_iter().enumerate() {
        fixture.set(row, name, DatabaseValue::String(title.into()));
        let at = ((day + days) * 24 + 9) * 60;
        fixture.set(row, starts, DatabaseValue::LocalDateTime(at));
    }
    fixture.settle();
    fixture
        .harness
        .click(format!("database-view.cell.0.{name}"));
    fixture.settle();
    fixture.harness.snapshot("a_cell_chosen_on_e_paper");

    fixture.edit(&DatabaseView::set_calendar_start(
        Database::VIEW_ID,
        Some(starts.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Calendar,
    ));
    fixture.settle();
    let review = format!("database-view.calendar.event.{}", fixture.row(1));
    fixture.harness.click(&review);
    fixture.settle();
    fixture
        .harness
        .snapshot("a_calendars_row_chosen_on_e_paper");
}
