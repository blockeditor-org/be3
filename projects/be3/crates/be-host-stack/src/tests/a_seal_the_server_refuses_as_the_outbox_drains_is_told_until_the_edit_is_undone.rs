use super::*;
use be_type_database::database::{Database, DatabaseContent};

/// A flush leaves its seal to the outbox, whose drain the server refuses it to. The replica,
/// opened again on the server's head, hears so itself as it seals the same once more, and pauses.
/// The person is told until the edit is undone, though the block's head never moves.
#[test]
fn a_seal_the_server_refuses_as_the_outbox_drains_is_told_until_the_edit_is_undone() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, DatabaseContent::CONTENT_TYPE);
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    editor.operate(Database::set_prefix("ROW"));
    wait_until("owes a seal for the prefix", |shared| shared.owing > 0);
    flush_and_send();
    named_with_little_room(&harness, block);
    let mut sends = Sends::of(&harness, block);

    editor.operate(Database::set_prefix(
        "p".repeat(be_block_content::metadata::MAX_NAME_BYTES),
    ));
    wait_until("owes a seal for the long prefix", |shared| shared.owing > 0);
    flush();
    sends.stand(block, "told the seal was refused");
    let head = with_shared(|shared| shared.graph.get(block).and_then(|node| node.head));

    editor.operate(Database::set_prefix("ROW"));
    // Sealed at once, as the flushes above asked for a seal it could not make: what it owes for
    // the edit may be gone before anyone looks.
    flush_and_send();
    wait_until("told nothing is wrong any more", |shared| {
        shared.sync_error.is_none() && shared.kept_back.is_empty()
    });
    assert_eq!(
        with_shared(|shared| shared.graph.get(block).and_then(|node| node.head)),
        head,
        "there was something to seal"
    );
}
