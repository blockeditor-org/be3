use super::*;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue};

/// A database's prefix is metadata its content holds, so one past the server's limit makes every
/// seal of it one the server refuses, though the server's journal holds the edit. No copy of
/// what it refused is set aside, the person is told, and once the prefix is short again
/// everything is saved.
#[test]
fn content_the_server_refuses_is_not_copied_nor_sent_again_until_an_edit_makes_it_pass() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    flush_and_send();
    // A seal whose objects the server lacks is published twice, so they are told by their commits.
    let sealed = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashSet::new()));
    let publishes = harness.relay().count({
        let sealed = sealed.clone();
        move |method, args| {
            if method != be_block_protocol::server::__args::SERVER_WRITE {
                return false;
            }
            let written = be_wasm_ops::wire::decode::<
                be_wasm_ops::wire::Schema,
                be_block_protocol::server::__args::ServerWriteArgs,
            >(args);
            for op in written.into_iter().flat_map(|written| written.ops) {
                if let be_block_protocol::Op::Publish {
                    block: of,
                    commit: Some(commit),
                    ..
                } = op
                    && of == block
                {
                    sealed.lock().unwrap().insert(commit.id);
                }
            }
            true
        }
    });
    let joins = harness.joins(block);
    // Refused, it is sealed no more until the next edit: nothing waits, and no flush sends it.
    let stands = |what: &str| {
        wait_until(what, |shared| {
            shared
                .module_error
                .as_ref()
                .is_some_and(|(from, why)| *from == block && why.contains("does not take"))
                && shared.owing == 0
                && shared.waiting == 0
                && !shared.draining
        });
        let seals = sealed.lock().unwrap().len();
        let (writes, joined) = (*publishes.borrow(), *joins.borrow());
        flush();
        flush();
        assert_eq!(unsent_commits(block), 0, "a copy was set aside");
        assert_eq!(sealed.lock().unwrap().len(), seals, "it was sealed again");
        assert_eq!(*publishes.borrow(), writes, "it was sent again");
        assert_eq!(*joins.borrow(), joined, "the replica joined again");
    };

    editor.operate(Database::set_prefix("p".repeat(70 * 1024)));
    wait_until("owes a seal for the long prefix", |shared| shared.owing > 0);
    flush();
    stands("told the seal was refused");

    let title = Uuid::from_u128(1);
    for text in ["one", "two"] {
        let (_, row) = Database::add_row([(title, DatabaseValue::String(text.into()))]);
        editor.operate(row);
        wait_until("owes a seal for the row", |shared| shared.owing > 0);
        flush();
        stands("told the row's seal was refused");
    }

    editor.operate(Database::set_prefix("ROW"));
    wait_until("owes a seal for the shorter prefix", |shared| {
        shared.owing > 0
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

fn unsent_commits(block: Uuid) -> usize {
    crate::wait_until("read the unsent edits", |shared| Some(aside(shared, block)))
}
