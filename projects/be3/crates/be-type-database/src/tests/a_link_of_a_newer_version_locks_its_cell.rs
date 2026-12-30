use be_block_model::{BlockRef, Document, List, Map, Misread, Model};
use be_wasm_schema::Schema;

use super::*;
use crate::database::{DatabaseRow, RowLink, RowRef};

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimedDatabase {
    schema: Option<BlockRef>,
    prefix: String,
    rows: List<TimedRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimedRow {
    values: Map<Uuid, DatabaseValue>,
    links: Map<RowLink, TimedLink>,
}

/// As `Linked`, with what a build that does not know it may not pass over.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct TimedLink {
    #[schema(critical)]
    until: Option<u32>,
}

/// Were it to look empty, another link would be set beside it.
#[test]
fn a_link_of_a_newer_version_locks_its_cell() {
    let (parent, add_parent) = DatabaseSchema::add_field("Parent", DatabaseFieldType::Relation);
    let fields = edited(&DatabaseSchemaContent::default(), [add_parent])
        .root()
        .fields();
    let link = RowLink {
        field: parent,
        target: RowRef::default(),
    };
    let row = TimedRow {
        links: [(link, TimedLink { until: Some(3) })].into_iter().collect(),
        ..TimedRow::default()
    };
    let newer = Document::new(&TimedDatabase {
        rows: [row].into_iter().collect(),
        ..TimedDatabase::default()
    });
    let database = DatabaseContent::from_bytes(&newer.to_bytes())
        .expect("the database reads")
        .root();
    let row: &DatabaseRow = &database.rows.iter().next().unwrap().value;
    assert_eq!(row.cell(&fields[0]), None);
    assert_eq!(row.misread(parent), Some(Misread::Newer));
    assert!(fields[0].locks(row));
}
