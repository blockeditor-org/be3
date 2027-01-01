use be_type_database::database::RowRef;

use super::*;
use be_type_database::database::Made;

#[test]
fn a_relation_cell_shows_the_title_of_the_row_it_links_to() {
    let mut fixture = editor(&[
        ("Title", DatabaseFieldType::String),
        ("Project", DatabaseFieldType::Relation),
    ]);
    let (title, project) = (fixture.fields[0], fixture.fields[1]);
    let projects = Uuid::new_v4();
    let mut listed = DatabaseContent::default();
    let (name, add_name) = Database::add_field("Name", DatabaseFieldType::String);
    listed.apply(&add_name);
    let (launch, add_launch) = Database::add_row(
        Made::default(),
        [(name, DatabaseValue::String("Launch".into()))],
    );
    listed.apply(&add_launch);
    fixture.harness.hold(Some(projects), listed);
    fixture.edit(&SchemaField::set_links_to(project, Some(projects)));
    fixture.set(0, title, DatabaseValue::String("Write the guide".into()));
    fixture.set(
        0,
        project,
        CellValue::Links(vec![RowRef {
            database: projects,
            row: launch.as_uuid(),
        }]),
    );

    let cell = format!("database-view.cell.0.{project}");
    fixture
        .harness
        .settle_until("the linked row's title", |harness| {
            harness.label(&cell) == "Launch"
        });
    fixture
        .harness
        .snapshot("a_relation_cell_shows_the_title_of_the_row_it_links_to");
}
