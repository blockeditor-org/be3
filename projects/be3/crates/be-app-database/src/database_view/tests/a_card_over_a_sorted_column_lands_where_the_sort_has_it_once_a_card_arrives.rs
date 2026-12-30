use be_type_database::database_view::{DatabaseViewSort, SortDirection};

use super::*;

/// The gap follows the sort when someone else adds a card to the column mid-drag.
#[test]
fn a_card_over_a_sorted_column_lands_where_the_sort_has_it_once_a_card_arrives() {
    let Board {
        mut fixture,
        status,
        done,
    } = board(&[("D", false), ("B", true), ("F", true), ("C", false)]);
    let name = fixture.fields[1];
    fixture.edit_view(DatabaseView::set_sort(Some(DatabaseViewSort {
        column: name.into(),
        direction: SortDirection::Ascending,
    })));
    fixture.harness.settle();
    let [d, b, _, c] = [0, 1, 2, 3].map(|index| fixture.row(index));
    let card = |row: ObjectId| format!("database-view.card.{}.lines", row.as_uuid());
    let over = fixture.harness.rect_of(&card(b)).center();
    fixture.lift(fixture.harness.rect_of(&card(d)).center(), over);
    fixture.harness.settle();

    fixture.set(3, status, DatabaseValue::Enum(done));
    fixture.harness.settle();
    let rest = fixture.harness.rect_of(&card(c));
    let slot = fixture.harness.rect_of(&card(b));
    let pitch = rest.top() - slot.top();
    assert!(
        pitch < slot.height() * 2.0,
        "C sits right after B, the gap for D after it, not before it: {slot:?}, {rest:?}"
    );
    fixture.put(over);
}
