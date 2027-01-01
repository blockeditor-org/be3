use super::*;
use crate::database_view::{FilterCondition, Wanted};

#[test]
fn a_view_shows_only_the_rows_every_filter_matches() {
    let (title, add_title) = Database::add_field("Title", DatabaseFieldType::String);
    let (status, add_status) = Database::add_field("Status", DatabaseFieldType::Enum);
    let fields = edited(&DatabaseContent::default(), [add_title, add_status])
        .root()
        .fields();
    let (open, done) = (Uuid::new_v4(), Uuid::new_v4());
    let rows = [
        ("Fix the login", Some(open)),
        ("Write the guide", Some(done)),
        ("Fix the docs", Some(done)),
        ("Fix the logout", None),
    ];
    let database = edited(
        &DatabaseContent::default(),
        rows.iter().map(|(name, state)| {
            let mut values = vec![(title, DatabaseValue::String((*name).into()))];
            values.extend(state.map(|state| (status, DatabaseValue::Enum(state))));
            Database::add_row(Made::default(), values).1
        }),
    );
    let (status_filter, not_done) = DatabaseView::add_filter(
        ObjectId::ROOT,
        status.into(),
        FilterCondition::NoneOf,
        [Wanted::Value(DatabaseValue::Enum(done))],
    );
    let (contains, fixes) = DatabaseView::add_filter(
        ObjectId::ROOT,
        title.into(),
        FilterCondition::Contains,
        [Wanted::Value(DatabaseValue::String("FIX".into()))],
    );
    let view = edited(&DatabaseViewContent::default(), [not_done, fixes]);

    let shown = |view: &DatabaseViewContent| {
        let view = view.root();
        let database = database.root();
        database
            .rows
            .iter()
            .filter(|row| view.shows(row, &fields))
            .map(|row| database.title(row.id, Some(title)))
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(&view), ["Fix the login", "Fix the logout"]);

    let set = edited(
        &view,
        [DatabaseView::set_filter_condition(
            contains,
            FilterCondition::IsEmpty,
        )],
    );
    assert!(shown(&set).is_empty());
    let removed = edited(&view, [DatabaseView::remove_filter(status_filter)]);
    assert_eq!(
        shown(&removed),
        ["Fix the login", "Fix the docs", "Fix the logout"]
    );
}
