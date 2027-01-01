use super::*;
use be_type_database::database::Made;

fn held(data: Data) -> Vec<Rc<DatabaseRow>> {
    let rows = data.rows;
    let ids = rows.keys().get_untracked();
    let held = ids.iter().map(|id| rows.get(id).get_untracked());
    held.map(|held| held.row).collect()
}

/// How many rows are made anew, and how many nodes a frame places, when another device changes
/// the first of `count` rows in a view of `kind`.
fn changed_by_an_edit(count: usize, kind: DatabaseViewKind) -> (usize, usize) {
    let mut fixture = viewed(&[
        ("Status", DatabaseFieldType::Enum),
        ("Name", DatabaseFieldType::String),
    ]);
    let (status, name) = (fixture.fields[0], fixture.fields[1]);
    let todo = fixture.option(status, "To do");
    let rows: Edit = (0..count)
        .flat_map(|index| {
            let named = DatabaseValue::String(format!("Row {index}"));
            Database::add_row(
                Made::default(),
                vec![(status, DatabaseValue::Enum(todo)), (name, named)],
            )
            .1
            .0
        })
        .collect();
    let database = fixture.database;
    fixture.edit(&rows);
    fixture.edit(&DatabaseView::set_group_by(
        Database::VIEW_ID,
        Some(status.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(Database::VIEW_ID, kind));

    let data = fixture.data();
    let before = held(data);
    let renamed = DatabaseValue::String("Renamed".to_owned());
    fixture.harness.store().edit::<DatabaseContent>(
        Some(database),
        &Database::set_value(fixture.row(0), name, Some(&renamed)),
    );
    fixture.harness.step(Vec::new());
    let after = held(data);
    assert_eq!(after[0].value(name), Some(&renamed));
    let made = before
        .iter()
        .zip(&after)
        .filter(|(before, after)| !Rc::ptr_eq(before, after))
        .count();
    let placed = fixture
        .harness
        .document()
        .performance()
        .latest()
        .work
        .placed;
    (made, placed)
}

#[test]
fn changing_one_row_of_many_derives_and_lays_out_only_that_row() {
    for kind in [
        DatabaseViewKind::List,
        DatabaseViewKind::Kanban,
        DatabaseViewKind::Spreadsheet,
    ] {
        let (made, placed) = changed_by_an_edit(300, kind);
        assert_eq!(made, 1, "{kind:?}");
        assert_eq!(placed, changed_by_an_edit(30, kind).1, "{kind:?}");
        assert!(placed > 0, "the row changed is in view: {kind:?}");
    }
}
