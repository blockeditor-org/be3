use super::*;
use crate::database::DatabaseRow;
use crate::database_view::{FilterCondition, ViewFilter, Wanted};

/// Two people each tick a value of one filter offline, one of them the same as the other's, and one
/// unticks a value: the merge asks for what is left. Unticking a value ticked twice takes both.
#[test]
fn values_a_filter_takes_on_both_sides_are_all_asked_for() {
    let (status, add_status) = Database::add_field("Status", DatabaseFieldType::Enum);
    let fields = edited(&DatabaseContent::default(), [add_status])
        .root()
        .fields();
    let [first, second, third] =
        [(); 3].map(|()| Wanted::Value(DatabaseValue::Enum(Uuid::new_v4())));
    let (id, filter) = DatabaseView::add_filter(
        ObjectId::ROOT,
        status.into(),
        FilterCondition::AnyOf,
        [first.clone()],
    );
    let base = edited(&DatabaseViewContent::default(), [filter]);
    let filter = |view: &DatabaseViewContent| view.read::<ViewFilter>(id).unwrap();
    let tick = |value: &Wanted| ViewFilter::add_value(id, value.clone());

    let (both, conflicts) = merged(
        &base,
        &edited(&base, [tick(&second), filter(&base).remove_value(&first)]),
        &edited(&base, [tick(&second), tick(&third)]),
    );

    assert_eq!(conflicts, 0);
    let rows = [&first, &second, &third].map(|wanted| {
        let Wanted::Value(value) = wanted else {
            panic!("each is a choice");
        };
        DatabaseRow {
            values: [(status, value.clone().into())].into_iter().collect(),
            ..DatabaseRow::default()
        }
    });
    let shown = |view: &DatabaseViewContent| {
        let filter = filter(view);
        rows.each_ref().map(|row| filter.matches(row, &fields))
    };
    assert_eq!(shown(&both), [false, true, true]);
    let unticked = edited(&both, [filter(&both).remove_value(&second)]);
    assert_eq!(shown(&unticked), [false, false, true]);
    let alone = edited(&both, [filter(&both).set_value(id, second)]);
    assert_eq!(shown(&alone), [false, true, false]);
}
