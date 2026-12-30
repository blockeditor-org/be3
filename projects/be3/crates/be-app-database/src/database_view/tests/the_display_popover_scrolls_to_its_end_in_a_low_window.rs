use be_sdk_beui::beui::{Input, ScrollDelta, Vec2};

use super::*;

#[test]
fn the_display_popover_scrolls_to_its_end_in_a_low_window() {
    let names = (1..=24)
        .map(|field| format!("Field number {field}"))
        .collect::<Vec<_>>();
    let fields = names
        .iter()
        .map(|name| (name.as_str(), DatabaseFieldType::String))
        .collect::<Vec<_>>();
    let mut fixture = editor(&fields);
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.settle();
    let last = format!("database-view.shown.{}", fixture.fields[23]);
    let harness = &mut fixture.harness;
    harness.set_size(Vec2::new(900.0, 420.0));

    harness.click("database-view.display");
    assert!(
        harness.rect_of(&last).top() > 420.0,
        "there are more fields than the window has room for"
    );
    harness.hover(harness.rect_of("database-view.kind.List").center());
    let down = ScrollDelta::Pixels(Vec2::new(0.0, -2000.0));
    harness.step(vec![Input::Scroll(down)]);
    harness.run();

    let last = harness.rect_of(&last);
    assert!(
        last.bottom() <= 420.0,
        "its end is reached by scrolling: {last:?}"
    );
    harness.snapshot("the_display_popover_scrolls_to_its_end_in_a_low_window");
}
