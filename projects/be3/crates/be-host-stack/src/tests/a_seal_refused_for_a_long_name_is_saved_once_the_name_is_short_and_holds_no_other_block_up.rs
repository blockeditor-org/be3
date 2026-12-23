use super::*;
use be_block_content::NAME;
use be_type_database::database::{Database, DatabaseContent};

/// Two databases are given the same prefix, and one has a name that leaves no room for it: the
/// server refuses that one's seal alone. Once its name is short, which moves no head as nothing
/// of it is saved, the same seal passes, with no other edit.
#[test]
fn a_seal_refused_for_a_long_name_is_saved_once_the_name_is_short_and_holds_no_other_block_up() {
    let harness = Harness::relayed();
    harness.connect();
    let blocks = [Uuid::new_v4(), Uuid::new_v4()];
    let mut editors = blocks.map(|block| {
        open(block, DatabaseContent::CONTENT_TYPE);
        let mut editor = Editor::<DatabaseContent>::attach(block);
        editor.wait("was sent the database", |_| true);
        editor
    });
    flush_and_send();
    let [long, other] = blocks;
    named_with_little_room(&harness, long);
    let prefix = "p".repeat(be_block_content::metadata::MAX_NAME_BYTES);
    let saved = |block| {
        let content = runtime().block_on(async {
            let another = harness.outside_peer().await;
            another.open::<DatabaseContent>(block).await
        });
        let content = content.expect("the database opens from the server");
        content.is_some_and(|content| content.root().prefix == prefix)
    };

    for editor in &mut editors {
        editor.operate(Database::set_prefix(prefix.clone()));
    }
    wait_until("owes both seals", |shared| shared.owing == 2);
    flush();
    wait_until("told one was refused", |shared| {
        let error = shared.error.as_ref().or(shared.sync_error.as_ref());
        shared.connected
            && shared.waiting == 0
            && !shared.draining
            && error.is_some_and(|error| error.contains("does not take"))
    });
    assert!(saved(other), "the other's was refused for it");
    assert!(!saved(long), "the server took the long name's");

    runtime().block_on(async {
        let another = harness.outside_peer().await;
        another
            .define(long, |metadata| metadata.insert(&NAME, &"Short".to_owned()))
            .await
            .expect("the server takes the name")
    });
    wait_until("told nothing is wrong any more", |shared| {
        shared.sync_error.is_none() && shared.error.is_none()
    });
    assert!(saved(long), "the seal the server takes now was not made");
}
