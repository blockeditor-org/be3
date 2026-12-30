use be_sdk_type_guest::editor::FromEditor;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue};

use super::*;
use be_type_database::database::Made;

/// Two edits made offline, each in a seal of its own, are sent by one drain: the server takes
/// the first and refuses the second. Only the second shows as not sent.
#[test]
fn an_edit_the_server_took_is_held_though_it_refused_the_one_after() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, DatabaseContent::CONTENT_TYPE);
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    editor.send(FromEditor::FollowLacking);
    flush_and_send();
    named_with_little_room(&harness, block);

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let (_, row) = Database::add_row(
        Made::default(),
        [(Uuid::from_u128(1), DatabaseValue::String("one".into()))],
    );
    editor.operate(row);
    editor.until("the row is lacking", |editor| {
        editor.mirror.lacking().len() == 1
    });
    flush();
    wait_until("sealed the row on the device", |shared| shared.waiting == 1);
    let prefix = "p".repeat(be_block_content::metadata::MAX_NAME_BYTES);
    editor.operate(Database::set_prefix(prefix));
    editor.until("the prefix is lacking too", |editor| {
        editor.mirror.lacking().len() == 2
    });
    flush();
    wait_until("sealed the prefix on the device", |shared| {
        shared.waiting == 2
    });

    harness.relay().offline(false);
    retry_now();
    wait_until("sent the row and set the prefix aside", |shared| {
        shared.connected && shared.waiting == 0 && !shared.draining && aside(shared, block) == 1
    });
    editor.until("the row is held and the prefix is not sent", |editor| {
        let lacking = editor.mirror.lacking();
        lacking.len() == 1 && lacking[0].failed
    });
}
