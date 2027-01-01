use super::*;

const SEARCH: &str = "database-view.search";

/// Neither is squeezed into what the heading leaves of a phone on a keyboard or held low: each keeps
/// the height it can be read at, in one scroll with the heading.
#[test]
fn in_a_low_narrow_place_a_month_and_a_plot_scroll_with_the_heading() {
    let day = be_sdk_beui::beui::datetime::Date::new(2026, 3, 4).days();
    for (kind, at, painting) in [
        (
            DatabaseViewKind::Calendar,
            format!("database-view.calendar.day.{day}"),
            "a_month_scrolled_on_a_low_phone",
        ),
        (
            DatabaseViewKind::Scatter,
            "database-view.scatter".to_owned(),
            "a_plot_scrolled_on_a_low_phone",
        ),
    ] {
        let mut fixture = many(kind);
        fixture.harness.set_size(Vec2::new(390.0, 240.0));
        fixture.harness.settle();
        assert!(fixture.harness.shown(SEARCH), "{painting}");
        fixture.harness.scroll(&at, Vec2::new(0.0, 400.0));
        fixture.harness.settle();
        fixture.harness.snapshot(painting);
        let search = fixture.harness.rect_of(SEARCH);
        assert!(search.bottom() <= 0.0, "{painting}: {search:?}");
    }
}
