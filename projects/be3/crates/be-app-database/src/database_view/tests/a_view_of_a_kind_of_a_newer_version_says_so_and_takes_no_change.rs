use be_block_model::{Document, List, Model};
use be_type_database::database_schema::SchemaField;
use be_type_database::database_view::DatabaseViewSort;
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimelineDatabase {
    prefix: String,
    rows: List<DatabaseRow>,
    fields: List<SchemaField>,
    title: Option<Uuid>,
    view: List<TimelineView>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimelineView {
    database: Option<be_block_model::BlockRef>,
    sorts: List<DatabaseViewSort>,
    kind: TimelineKind,
}

/// As `DatabaseViewKind`, with one more.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum TimelineKind {
    #[default]
    #[schema(default)]
    Spreadsheet,
    Kanban,
    Scatter,
    List,
    Calendar,
    Timeline,
}

/// The view is shown as a table, and what it keeps takes no change, which its settings say with
/// why. The table's rows and fields are changed as ever.
#[test]
fn a_view_of_a_kind_of_a_newer_version_says_so_and_takes_no_change() {
    let name = Uuid::from_u128(1);
    let field = SchemaField {
        name: "Name".to_owned(),
        ..SchemaField::default()
    };
    let view = TimelineView {
        kind: TimelineKind::Timeline,
        ..TimelineView::default()
    };
    let database = Document::new(&TimelineDatabase {
        fields: List::with_ids([(ObjectId::from_uuid(name), field)]),
        view: List::with_ids([(Database::VIEW_ID, view)]),
        ..TimelineDatabase::default()
    });
    let mut fixture = holding(
        DatabaseContent::from_bytes(&database.to_bytes()).expect("the database reads"),
        vec![name],
        true,
    );
    fixture.settle();
    let before = fixture.database();
    fixture.harness.click("database-view.display");
    fixture.settle();
    fixture
        .harness
        .snapshot("a_view_of_a_kind_of_a_newer_version_says_so");
    fixture.harness.click("database-view.kind.List");
    fixture.settle();
    assert_eq!(fixture.database(), before);
    fixture.harness.click("database-view.columns");
    fixture.settle();
    fixture.harness.click("database-schema.add-field");
    fixture.harness.click("database-view.new");
    fixture.settle();
    let after = fixture.database();
    assert_eq!((after.rows.len(), after.fields().len()), (1, 2));

    fixture.harness.set_size(Vec2::new(390.0, 844.0));
    fixture.settle();
    fixture.harness.click("database-view.filter-and-display");
    for _ in 0..30 {
        fixture
            .harness
            .advance(std::time::Duration::from_millis(16));
        fixture.settle();
    }
    fixture
        .harness
        .snapshot("a_view_of_a_kind_of_a_newer_version_says_so_on_a_phone");
}
