use super::*;
use be_type_database::database::{Database, DatabaseContent};

/// Another device names a database while a long prefix here is unsealed, and the server refuses
/// their merge. The prefix is undone: what is left is what the replica's own commit holds, which
/// is not the server's head, so it still has the name to merge in.
#[test]
fn an_edit_undone_under_a_merge_the_server_refused_is_saved_and_told_no_more() {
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
    editor.operate(Database::set_prefix(
        "p".repeat(be_block_content::metadata::MAX_NAME_BYTES),
    ));
    wait_until("owes a seal for the long prefix", |shared| shared.owing > 0);
    let mut sends = Sends::of(&harness, block);
    let name = name_with_little_room(&harness, block);
    sends.stand(block, "told the merge was refused");

    editor.operate(Database::set_prefix("ROW"));
    flush_and_send();
    wait_until("told nothing is wrong any more", |shared| {
        shared.sync_error.is_none() && shared.kept_back.is_empty()
    });
    assert_eq!(unsent_commits(block), 0);

    // The head the server has holds as much already, so an edit after shows it saves again.
    editor.operate(Database::set_prefix("NEXT"));
    wait_until("owes a seal for the next prefix", |shared| {
        sends.due(shared)
    });
    flush_and_send();
    assert_eq!(
        named_and_prefixed(&harness, block),
        (Some(name), Some("NEXT".to_owned()))
    );
}
