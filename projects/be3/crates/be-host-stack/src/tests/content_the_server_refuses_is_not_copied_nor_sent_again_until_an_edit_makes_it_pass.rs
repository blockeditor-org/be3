use super::*;
use be_type_database::database::Made;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue};

/// A database's prefix is metadata its content holds, so under a name that leaves it little room
/// a long one makes every seal of it one the server refuses, though its journal holds the edit. No copy of
/// what it refused is set aside, the person is told, and once the prefix is short again
/// everything is saved.
#[test]
fn content_the_server_refuses_is_not_copied_nor_sent_again_until_an_edit_makes_it_pass() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, DatabaseContent::CONTENT_TYPE);
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    flush_and_send();
    named_with_little_room(&harness, block);
    let mut sends = Sends::of(&harness, block);

    editor.operate(Database::set_prefix(
        "p".repeat(be_block_content::metadata::MAX_NAME_BYTES),
    ));
    sends.stand(block, "told the seal was refused");

    noticed("does not take");
    be_host_base::notices::clear();
    let title = Uuid::from_u128(1);
    for text in ["one", "two"] {
        let (_, row) = Database::add_row(
            Made::default(),
            [(title, DatabaseValue::String(text.into()))],
        );
        editor.operate(row);
        sends.stand(block, "told the row's seal was refused");
    }
    let told = notices_about("does not take");
    assert_eq!(told, [""; 0], "each refusal is told anew");

    editor.operate(Database::set_prefix("ROW"));
    wait_until("owes a seal for the shorter prefix", |shared| {
        sends.due(shared)
    });
    flush_and_send();
    assert_eq!(unsent_commits(block), 0);
    wait_until("told nothing is wrong any more", |shared| {
        shared.kept_back.is_empty() && shared.sync_error.is_none()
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
