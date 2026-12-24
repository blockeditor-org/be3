use be_sdk_beui::BlockQuery;

use super::*;

/// On its way to the folder the row opened a gap below it, which still closes as it is dropped: the
/// row takes what is left of it, so what is below goes in one step where it stays.
#[test]
fn a_row_dropped_into_an_open_folder_as_its_gap_closes_takes_what_is_left_of_it() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let first = named_block(8, PLAIN, Uuid::from_u128(4), "First");
    let listed = folder_of(&mut fixture, 4, "Folder", vec![first.clone()]);
    let notes = named_block(5, PLAIN, MY_FILES, "Notes");
    let plans = named_block(6, PLAIN, MY_FILES, "Plans");
    let todo = named_block(7, PLAIN, MY_FILES, "Todo");
    my_files(
        &mut fixture,
        vec![listed.clone(), notes.clone(), plans.clone(), todo.clone()],
    );
    fixture.settle();
    expand(&mut fixture, &listed, vec![first.clone()]);
    let resting = fixture.row(plans.id);

    fixture.lift(todo.id);
    let below_notes = across(fixture.row(notes.id), 0.8);
    assert!(fixture.carry(below_notes));
    fixture.test.settle();
    let middle = fixture.row(listed.id).center();
    assert!(fixture.carry(middle));
    fixture.test.advance(std::time::Duration::from_millis(16));
    fixture.test.run();
    fixture.test.drag_own(middle, true);
    fixture.test.run();
    assert!(
        fixture.row(plans.id).top() > resting.top(),
        "the gap still closes"
    );
    let moved = named_block(7, PLAIN, listed.id, "Todo");
    let inside = BlockQuery::References(listed.id);
    fixture.host.set_blocks(inside, vec![first, moved]);
    fixture.host.set_blocks(
        BlockQuery::References(MY_FILES),
        vec![listed, notes, plans.clone()],
    );
    fixture.test.run();
    let shown = fixture.row(plans.id);
    assert!(shown.top() > resting.top(), "the row is listed above it");
    fixture.settle();
    assert_eq!(fixture.row(plans.id), shown);
}
