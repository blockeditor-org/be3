use super::*;
use be_type_database::database::{Database, DatabaseContent};

/// The server refuses a seal that waited in the outbox of a block closed since. No replica here
/// tells of it, so the stack does, for as long as the block stays on the head without it.
#[test]
fn a_seal_the_server_refuses_of_a_closed_block_stays_told_until_the_block_moves_on() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, DatabaseContent::CONTENT_TYPE);
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    flush_and_send();
    named_with_little_room(&harness, block);
    editor.operate(Database::set_prefix(
        "p".repeat(be_block_content::metadata::MAX_NAME_BYTES),
    ));
    wait_until("owes a seal for the prefix", |shared| shared.owing > 0);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    flush();
    wait_until("sealed the prefix on the device", |shared| {
        shared.waiting > 0
    });
    drop(editor);
    close(block);
    wait_until("closed the database", |shared| {
        !shared.blocks.contains_key(&block)
    });

    harness.relay().offline(false);
    retry_now();
    let told = |shared: &Shared| {
        let error = shared.sync_error.as_ref();
        error.is_some_and(|error| error.contains("does not take"))
    };
    wait_until("told the seal was refused", |shared| {
        shared.connected && shared.waiting == 0 && !shared.draining && told(shared)
    });
    noticed("does not take");
    be_host_base::notices::clear();
    flush_and_send();
    assert!(with_shared(told).expect("the stack is running"));

    let mut sends = Sends::of(&harness, block);
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database again", |database| {
        !database.root().prefix.is_empty()
    });
    // The replica opened on the journal owes the seal itself, and is refused it.
    wait_until("owes a seal for the long prefix", |shared| shared.owing > 0);
    sends.stand(block, "told the seal was refused again");
    assert_eq!(notices_about("does not take"), [""; 0], "told anew");
    editor.operate(Database::set_prefix("ROW"));
    flush_and_send();
    wait_until("told nothing is wrong any more", |shared| {
        shared.sync_error.is_none() && shared.kept_back.is_empty()
    });
}
