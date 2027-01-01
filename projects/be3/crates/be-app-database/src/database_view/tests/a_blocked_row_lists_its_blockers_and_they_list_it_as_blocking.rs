use be_type_database::database::RowRef;

use super::*;

#[test]
fn a_blocked_row_lists_its_blockers_and_they_list_it_as_blocking() {
    let mut fixture = editor(&[
        ("Title", DatabaseFieldType::String),
        ("Blocked by", DatabaseFieldType::Relation),
    ]);
    let (title, blocked_by) = (fixture.fields[0], fixture.fields[1]);
    let database = fixture.database;
    fixture.links(blocked_by, database, true, "Blocking");
    fixture.set(0, title, DatabaseValue::String("Fix the login".into()));
    fixture.set(
        1,
        title,
        DatabaseValue::String("Retry on slow networks".into()),
    );
    fixture.set(
        2,
        title,
        DatabaseValue::String("Show a retry banner".into()),
    );
    let rows = fixture.database();
    let id = |index: usize| rows.rows.get_index(index).unwrap().id;
    let link = |index: usize| RowRef {
        database,
        row: id(index).as_uuid(),
    };
    for blocker in [0, 1] {
        fixture.edit(&Database::link(id(2), blocked_by, link(blocker)));
    }
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.settle();

    fixture
        .harness
        .click(format!("database-view.list.row.{}", id(0).as_uuid()));
    fixture
        .harness
        .settle_until("the blocking row to show", |harness| {
            harness.shown(&format!(
                "database-view.detail.links.{}.{}.remove",
                ColumnRef::inverse(database, blocked_by).id(),
                id(2).as_uuid()
            ))
        });
    fixture
        .harness
        .snapshot("a_blocked_row_lists_its_blockers_and_they_list_it_as_blocking");
    fixture.harness.snapshot_looks("the_page_of_a_row");

    fixture.harness.click(format!(
        "database-view.detail.links.{}.{}.remove",
        ColumnRef::inverse(database, blocked_by).id(),
        id(2).as_uuid()
    ));
    fixture.settle();
    assert_eq!(
        fixture
            .database()
            .rows
            .get(id(2))
            .unwrap()
            .links_of(blocked_by),
        [link(1)]
    );
}
