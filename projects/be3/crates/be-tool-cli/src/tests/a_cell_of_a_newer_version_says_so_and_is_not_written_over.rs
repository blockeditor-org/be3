use be_block_model::{Document, List, Map, Model, ObjectId};
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerDatabase {
    prefix: String,
    rows: List<NewerRow>,
    fields: List<SchemaField>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerRow {
    values: Map<Uuid, NewerCell>,
}

/// As `DatabaseValue`, with one more.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerValue {
    String(String),
    Number(f64),
    Enum(Uuid),
    Block(Uuid),
    Boolean(bool),
    Color(u32),
    Datetime(i64),
    Relation(u32),
    Links(u32),
    Date(i64),
    LocalDateTime(i64),
    Duration(u32),
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerCell {
    Value(NewerValue),
}

#[tokio::test]
async fn a_cell_of_a_newer_version_says_so_and_is_not_written_over() {
    let harness = Harness::start().await;
    let tracker = Tracker::new(harness.owner().await, sources());
    let board = board(&tracker).await;
    let peer = tracker.peer();
    let held = peer.open::<DatabaseContent>(board.database).await;
    let held = held.unwrap().unwrap();
    let row = NewerRow {
        values: [(board.status, NewerCell::Value(NewerValue::Duration(90)))]
            .into_iter()
            .collect(),
    };
    let newer = Document::new(&NewerDatabase {
        prefix: "NEW".to_owned(),
        rows: List::with_ids([(ObjectId::from_uuid(Uuid::from_u128(1)), row)]),
        fields: held.root().fields,
    });
    let content = DatabaseContent::from_bytes(&newer.to_bytes()).expect("the rest reads");
    let head = peer.local_head(board.database);
    peer.save(board.database, &content, head).await.unwrap();
    tracker.invalidate().await;

    let rows = tracker.list(board.database, &[]).await.unwrap();
    assert_eq!(
        pairs(&rows[0]),
        [("Status".to_owned(), "From a newer version".to_owned())]
    );
    let refused = tracker
        .update(
            board.database,
            &rows[0].id,
            &[set("Status", "Done")],
            Body::Keep,
        )
        .await;
    assert_eq!(
        refused.err().as_deref(),
        Some(
            "A newer version of be-host changed Status. Update this device to make changes there."
        )
    );

    harness.stop().await;
}
