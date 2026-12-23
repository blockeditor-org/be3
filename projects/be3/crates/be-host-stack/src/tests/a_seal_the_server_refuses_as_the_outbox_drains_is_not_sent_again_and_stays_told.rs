use super::*;
use be_type_database::database::{Database, DatabaseContent};

/// A flush leaves its seal to the outbox, whose drain the server refuses it to. The replica,
/// opened again on the server's head, sends no other of the same content, and the person is told
/// for as long as the server does not take it: until an edit makes it pass.
#[test]
fn a_seal_the_server_refuses_as_the_outbox_drains_is_not_sent_again_and_stays_told() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    flush_and_send();
    named_with_little_room(&harness, block);
    let mut sends = Sends::of(&harness, block);

    editor.operate(Database::set_prefix(
        "p".repeat(be_block_content::metadata::MAX_NAME_BYTES),
    ));
    wait_until("owes a seal for the prefix", |shared| shared.owing > 0);
    flush();
    sends.stand(block, "told the seal was refused");
    assert_eq!(sends.stood, 1, "sealed the same again");
    let told = |shared: &Shared| {
        let error = shared.sync_error.as_ref();
        error.is_some_and(|error| error.contains("does not take"))
    };
    assert!(with_shared(told).expect("the stack is running"));

    editor.operate(Database::set_prefix("ROW"));
    wait_until("owes a seal for the shorter prefix", |shared| {
        sends.due(shared)
    });
    flush_and_send();
    wait_until("told nothing is wrong any more", |shared| {
        shared.sync_error.is_none() && shared.error.is_none()
    });
}
