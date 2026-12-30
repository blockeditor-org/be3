use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent};
use be_type_database::database::RowRef;

use super::*;
use be_type_database::database::Made;

#[test]
fn a_list_waits_for_the_rows_its_relations_name() {
    let [view, database, projects] = [1, 2, 3].map(Uuid::from_u128);

    let mut project_rows = DatabaseContent::default();
    let (name, add_name) = Database::add_field("Name", DatabaseFieldType::String);
    project_rows.apply(&add_name);
    let (launch, add_launch) = Database::add_row(
        Made::default(),
        [(name, DatabaseValue::String("Launch".into()))],
    );
    project_rows.apply(&add_launch);

    let mut rows = DatabaseContent::default();
    let (title, add_title) = Database::add_field("Title", DatabaseFieldType::String);
    rows.apply(&add_title);
    let (project, add_project) = Database::add_field("Project", DatabaseFieldType::Relation);
    rows.apply(&add_project);
    rows.apply(&SchemaField::set_links_to(project, Some(projects)));
    let (row, add_row) = Database::add_row(
        Made::default(),
        [
            (
                title,
                DatabaseValue::String("Write the guide".into()).into(),
            ),
            (
                project,
                CellValue::Links(vec![RowRef {
                    database: projects,
                    row: launch.as_uuid(),
                }]),
            ),
        ],
    );
    rows.apply(&add_row);
    let mut shown = DatabaseViewContent::new(&DatabaseView::of(database));
    shown.apply(&DatabaseView::set_kind(
        ObjectId::ROOT,
        DatabaseViewKind::List,
    ));

    let mut harness = BeuiTest::<DatabaseViewRoot>::editing(view);
    harness.store().add_block(BlockInfo::new(
        projects,
        DatabaseContent::CONTENT_TYPE,
        BlockParent::Root,
    ));
    harness.store().add_block(BlockInfo::new(
        database,
        DatabaseContent::CONTENT_TYPE,
        BlockParent::Root,
    ));
    harness.hold(None, shown);
    harness.hold(Some(database), rows);
    harness.run();

    let line = format!("database-view.list.row.{}", row.as_uuid());
    assert!(harness.shown("editor.loading"));
    assert!(!harness.shown(&line));

    harness.hold(Some(projects), project_rows);
    harness.run();

    assert!(!harness.shown("editor.loading"));
    assert!(harness.label(&line).contains("Launch"));
}
