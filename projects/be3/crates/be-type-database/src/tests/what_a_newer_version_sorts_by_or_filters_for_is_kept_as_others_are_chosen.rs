use be_block_model::{Anchor, FieldRef, List, Model};
use be_wasm_schema::Schema;

use super::*;
use crate::database::RowRef;
use crate::database_view::{
    ColumnRef, FilterCondition, InverseRef, SortDirection, ViewFilter, Wanted,
};

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerSort {
    column: Option<NewerColumn>,
    direction: SortDirection,
}

/// As `ColumnRef`, with one more.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerColumn {
    Field(Uuid),
    Inverse(InverseRef),
    Made(bool),
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerWanted {
    wanted: Option<NewerKind>,
}

/// As `Wanted`, with one more.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerKind {
    Value(DatabaseValue),
    Row(RowRef),
    Text(String),
}

/// What it does not read comes first, where setting the first would be refused.
#[test]
fn what_a_newer_version_sorts_by_or_filters_for_is_kept_as_others_are_chosen() {
    let [one, two] = [1, 2].map(|id| ColumnRef::from(Uuid::from_u128(id)));
    let sorts = FieldRef::<DatabaseView, List<NewerSort>>::new(DatabaseView::SORTS.index());
    let sort = |column| {
        let sort = NewerSort {
            column: Some(column),
            direction: SortDirection::Ascending,
        };
        sorts.insert(ObjectId::ROOT, Anchor::End, &sort).1.into()
    };
    let (filter, add_filter) =
        DatabaseView::add_filter(ObjectId::ROOT, one, FilterCondition::AnyOf, []);
    let wanted = FieldRef::<ViewFilter, List<NewerWanted>>::new(ViewFilter::VALUES.index());
    let number = |number| Wanted::Value(DatabaseValue::Number(number));
    let newer = NewerWanted {
        wanted: Some(NewerKind::Text("a".into())),
    };
    let view = edited(
        &DatabaseViewContent::default(),
        [
            sort(NewerColumn::Made(true)),
            sort(NewerColumn::Field(one.id())),
            sort(NewerColumn::Field(two.id())),
            add_filter,
            wanted.insert(filter, Anchor::End, &newer).1.into(),
            ViewFilter::add_value(filter, number(1.0)),
            ViewFilter::add_value(filter, number(2.0)),
        ],
    );
    let sorts = |view: &DatabaseViewContent| {
        let sorts = view.root().sorts;
        sorts.iter().map(|sort| sort.read()).collect::<Vec<_>>()
    };
    let (up, down) = (SortDirection::Ascending, SortDirection::Descending);
    let set = |sort| edited(&view, [view.root().set_sort(ObjectId::ROOT, sort)]);
    let next = Some((two, up));
    assert_eq!(sorts(&view), [None, Some((one, up)), next]);
    assert_eq!(
        sorts(&set(Some((one, down)))),
        [None, Some((one, down)), next]
    );
    assert_eq!(sorts(&set(next)), [None, next]);
    assert_eq!(sorts(&set(None)), [None]);

    let three = number(3.0);
    let held = view.read::<ViewFilter>(filter).unwrap();
    let set = edited(&view, [held.set_value(filter, three.clone())]);
    let held = set.read::<ViewFilter>(filter).unwrap();
    let values: Vec<_> = held.values.iter().map(|held| held.wanted.clone()).collect();
    assert_eq!(values, [None, Some(three)]);
}
