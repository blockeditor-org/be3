use super::*;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);
const WIDE: Vec2 = Vec2::new(900.0, 600.0);
const SEARCH: &str = "database-view.search";
const TITLE: &str = "database-view.new";

fn scrolled(fixture: &mut Fixture, at: &str) {
    fixture.harness.scroll(at, Vec2::new(0.0, 400.0));
    fixture.harness.settle();
}

/// Scrolls `kind`'s rows at `at`, and answers where `head` is then, which stays.
fn scrolls(fixture: &mut Fixture, at: &str, head: Option<&str>, painting: &str) {
    fixture.harness.set_size(PHONE);
    fixture.harness.settle();
    for part in [SEARCH, TITLE] {
        assert!(fixture.harness.shown(part), "{part} is above {painting}");
    }
    scrolled(fixture, at);
    for part in [SEARCH, TITLE] {
        assert!(
            !fixture.harness.shown(part),
            "{part} scrolled away with {painting}"
        );
    }
    if let Some(head) = head {
        let head = fixture.harness.rect_of(head);
        assert!(
            head.top() >= -0.5 && head.bottom() < 120.0,
            "the head of a column of {painting} stays at the top, at {head:?}"
        );
    }
    fixture.harness.snapshot(painting);

    // In a wide place it stands still, and the rows alone scroll.
    fixture.harness.set_size(WIDE);
    fixture.harness.settle();
    let above = fixture.harness.rect_of(SEARCH);
    scrolled(fixture, at);
    assert!(fixture.harness.shown(SEARCH));
    assert_eq!(fixture.harness.rect_of(SEARCH), above, "{painting}, wide");
}

#[test]
fn in_a_narrow_place_the_heading_scrolls_away_with_the_rows_and_the_columns_heads_stay() {
    let mut list = many(DatabaseViewKind::List);
    scrolls(
        &mut list,
        "database-view.list",
        None,
        "a_list_scrolled_on_a_phone",
    );

    let mut table = many(DatabaseViewKind::Spreadsheet);
    let column = format!("database-view.column.{}", table.fields[0]);
    scrolls(
        &mut table,
        "database-view.spreadsheet",
        Some(&column),
        "a_table_scrolled_on_a_phone",
    );

    let mut board = many(DatabaseViewKind::Kanban);
    let status = board.fields[1];
    let todo = board
        .database()
        .fields()
        .into_iter()
        .find(|field| field.id == status)
        .unwrap()
        .enum_options[0]
        .id;
    scrolls(
        &mut board,
        &format!("database-view.kanban.column.{todo}"),
        Some(&format!("database-view.kanban.add.{todo}")),
        "a_board_scrolled_on_a_phone",
    );

    let mut week = many(DatabaseViewKind::Calendar);
    week.harness.click("database-view.calendar.layout");
    week.settle();
    let fair = format!("database-view.calendar.event.{}", week.row(0));
    scrolls(
        &mut week,
        "database-view.calendar.hours",
        Some(&fair),
        "a_week_scrolled_on_a_phone",
    );
}
