use be_sdk_beui::beui::{BackGesture, Input};

use super::*;

const WIDE: Vec2 = Vec2::new(1600.0, 900.0);
const PHONE: Vec2 = Vec2::new(390.0, 844.0);

fn ask(fixture: &mut Fixture, display: &str) {
    if !fixture.harness.shown("database-view.columns") {
        fixture.harness.click(display);
        fixture.settle();
    }
    fixture.harness.click("database-view.columns");
    fixture.settle();
}

/// Each row opened since is in front of them in the same pane, also the one that was open, and on a
/// phone a back closes the pane.
#[test]
fn the_fields_come_back_to_the_front_when_asked_for_again() {
    let mut fixture = named_table(&["Ship it", "Sail it"]);
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.settle();
    fixture.harness.set_size(WIDE);
    ask(&mut fixture, "database-view.display");
    assert!(fixture.harness.shown("database.fields"));
    for row in [0, 1, 1] {
        let line = format!("database-view.list.row.{}", fixture.row(row).as_uuid());
        fixture.harness.click(&line);
        fixture.settle();
        assert!(
            !fixture.harness.shown("database.fields"),
            "row {row} is in front"
        );
        ask(&mut fixture, "database-view.display");
        assert!(fixture.harness.shown("database.fields"));
    }

    fixture.harness.set_size(PHONE);
    fixture.settle();
    for _ in 0..2 {
        ask(&mut fixture, "database-view.filter-and-display");
        assert!(fixture.harness.shown("database.fields"));
        assert!(fixture.harness.handles_back());
        let back = Input::Back(BackGesture::Invoked);
        fixture.harness.step(vec![back]);
        fixture.settle();
        assert!(!fixture.harness.shown("database.fields"));
    }
}
