use super::*;
use crate::database::DatabaseRow;
use crate::database_view::{FilterCondition, ViewFilter};

/// Two people each tick a value of one filter offline, one of them the same as the other's, and one
/// unticks a value: the merge asks for what is left. Unticking a value ticked twice takes both.
#[test]
fn values_a_filter_takes_on_both_sides_are_all_asked_for() {
    let status = Uuid::new_v4();
    let [first, second, third] = [(); 3].map(|()| DatabaseValue::Enum(Uuid::new_v4()));
    let (id, filter) =
        DatabaseView::add_filter(Some(status.into()), FilterCondition::AnyOf, [first.clone()]);
    let base = edited(&DatabaseViewContent::default(), [filter]);
    let filter = |view: &DatabaseViewContent| view.read::<ViewFilter>(id).unwrap();
    let tick = |value: &DatabaseValue| ViewFilter::add_value(id, value.clone());

    let (both, conflicts) = merged(
        &base,
        &edited(&base, [tick(&second), filter(&base).remove_value(&first)]),
        &edited(&base, [tick(&second), tick(&third)]),
    );

    assert_eq!(conflicts, 0);
    let rows = [first, second.clone(), third.clone()].map(|value| DatabaseRow {
        values: [(status, value)].into_iter().collect(),
        ..DatabaseRow::default()
    });
    let shown = |view: &DatabaseViewContent| {
        let filter = filter(view);
        rows.each_ref().map(|row| filter.matches(row, &[]))
    };
    assert_eq!(shown(&both), [false, true, true]);
    let unticked = edited(&both, [filter(&both).remove_value(&second)]);
    assert_eq!(shown(&unticked), [false, false, true]);
    let alone = edited(&both, [filter(&both).set_value(id, second)]);
    assert_eq!(shown(&alone), [false, true, false]);
}
