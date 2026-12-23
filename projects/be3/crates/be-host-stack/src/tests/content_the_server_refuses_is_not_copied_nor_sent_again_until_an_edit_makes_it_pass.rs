use super::*;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue};

/// A database's prefix is metadata its content holds, so one past the server's limit makes every
/// seal of it one the server refuses, though the server's journal holds the edit. No copy of
/// what it refused is set aside, the person is told, and once the prefix is short again
/// everything is saved.
#[test]
fn content_the_server_refuses_is_not_copied_nor_sent_again_until_an_edit_makes_it_pass() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    flush_and_send();
    let mut sends = Sends::of(&harness, block);

    editor.operate(Database::set_prefix("p".repeat(70 * 1024)));
    sends.stand(block, "told the seal was refused");

    let title = Uuid::from_u128(1);
    for text in ["one", "two"] {
        let (_, row) = Database::add_row([(title, DatabaseValue::String(text.into()))]);
        editor.operate(row);
        sends.stand(block, "told the row's seal was refused");
    }

    editor.operate(Database::set_prefix("ROW"));
    wait_until("owes a seal for the shorter prefix", |shared| {
        sends.due(shared)
    });
    flush_and_send();
    assert_eq!(unsent_commits(block), 0);
    wait_until("told nothing is wrong any more", |shared| {
        shared.module_error.is_none() && shared.error.is_none()
    });
    let saved = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .open::<DatabaseContent>(block)
            .await
            .expect("the database opens from the server")
            .expect("the database was saved")
    });
    assert_eq!(saved.root().rows.len(), 2, "the rows were saved");
}
