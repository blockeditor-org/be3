use be_block_model::{BlockRef, Document, List, Map, Misread, Model};
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RuinedDatabase {
    prefix: String,
    rows: List<RuinedRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RuinedRow {
    values: Map<Uuid, RuinedCell>,
    links: Vec<BlockRef>,
}

/// As `DatabaseValue`, but its number is a block.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum RuinedValue {
    String(String),
    Number(BlockRef),
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum RuinedCell {
    Value(RuinedValue),
}

/// A cell may be of a column no longer there, and what is damaged is shown nowhere, so no one could
/// take the block out of either by hand.
#[test]
fn a_block_only_damaged_cells_link_leaves_the_database() {
    let (field, old, new) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let row = RuinedRow {
        values: [(field, RuinedCell::Value(RuinedValue::Number(BlockRef(old))))]
            .into_iter()
            .collect(),
        links: vec![BlockRef(old)],
    };
    let ruined = Document::new(&RuinedDatabase {
        rows: List::with_ids([(ObjectId::from_uuid(Uuid::from_u128(11)), row)]),
        ..RuinedDatabase::default()
    });
    let database = DatabaseContent::from_bytes(&ruined.to_bytes()).expect("the database reads");
    assert_eq!(database.block_refs(), [old]);
    assert_eq!(database.misread(), Some(Misread::Damaged));
    let changes = |change| {
        database
            .child_operations(change, 0)
            .expect("a database takes child changes")
    };
    let deleted = changes(ChildChange::Delete(old));
    assert_eq!(database.refuses_child(&deleted, &[old]), None);
    let left = edited(&database, deleted);
    assert!(left.block_refs().is_empty());
    assert_eq!(left.misread(), None);

    // One that takes its place would be linked nowhere.
    let replaced = changes(ChildChange::Replace { old, new });
    let refused = database.refuses_child(&replaced, &[old]);
    assert_eq!(refused, Some(Misread::Damaged));
}
