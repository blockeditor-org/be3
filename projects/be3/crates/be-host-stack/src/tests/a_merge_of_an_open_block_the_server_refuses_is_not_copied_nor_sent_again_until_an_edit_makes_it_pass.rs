use super::*;
use be_type_database::database::{Database, DatabaseContent};

/// An open database's unsealed prefix and a name another device gave it are each within the
/// server's metadata limit, and their merge is over it. The replica makes it once, no copy is
/// set aside, as the server's journal holds the prefix, and a shorter one saves both.
#[test]
fn a_merge_of_an_open_block_the_server_refuses_is_not_copied_nor_sent_again_until_an_edit_makes_it_pass()
 {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    editor.operate(Database::set_prefix("A"));
    wait_until("owes a seal for the first prefix", |shared| {
        shared.owing > 0
    });
    flush_and_send();
    editor.operate(Database::set_prefix("p".repeat(40 * 1024)));
    wait_until("owes a seal for the long prefix", |shared| shared.owing > 0);

    let mut sends = Sends::of(&harness, block);
    let name = "n".repeat(40 * 1024);
    let outside = runtime();
    let another = outside.block_on(harness.outside_peer());
    outside
        .block_on(another.define(block, |metadata| {
            metadata.insert(&be_block_content::NAME, &name)
        }))
        .expect("the server takes the name");
    sends.stand(block, "told the merge was refused");

    editor.operate(Database::set_prefix("ROW"));
    wait_until("owes a seal for the shorter prefix", |shared| {
        sends.due(shared)
    });
    flush_and_send();
    assert_eq!(unsent_commits(block), 0);
    let summary = outside
        .block_on(another.summary(block))
        .expect("the database is read");
    let metadata = another.metadata(&summary).expect("its metadata opens");
    assert_eq!(metadata.get(&be_block_content::NAME), Some(name));
    assert_eq!(
        metadata.get(&be_block_content::ROW_PREFIX).as_deref(),
        Some("ROW")
    );
}
