use super::*;

/// What was kept of an edit not saved yet as the app was killed does not open under its block's
/// key: the person is told that it was not sent, at the next start alone, and the block opens as it
/// was saved.
#[test]
fn kept_edits_that_do_not_open_are_told_once_and_the_block_opens_without_them() {
    let harness = Harness::start();
    let directory = harness.directory.join("local");
    let organization = Uuid::now_v7();
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(directory.clone())
    };
    start(local());
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    wait_for_count(block, 2);
    flush();
    wait_until("saved the first edit", |shared| {
        shared.waiting == 0 && !shared.draining
    });
    add(block, 3);
    wait_for_count(block, 5);
    let peer = crate::wait_until("has its peer", |shared| shared.peer.clone());
    wait_until_kept(&peer, block);
    peer.write_waiting().expect("they are written");
    drop(peer);
    kill();
    // The edits kept for its replica (`Table::OpenEdit`), and the journal that has them too
    // (`Table::JournalEntry`).
    let database =
        rusqlite::Connection::open(directory.join(crate::REFS_FILE)).expect("the records open");
    let kept = "kind = 39 AND instr(key, ?1) > 0";
    let sealed = database.query_row(
        &format!("SELECT value FROM refs WHERE {kept}"),
        [block.as_bytes()],
        |row| row.get::<_, Vec<u8>>(0),
    );
    let mut sealed = sealed.expect("the edit is kept");
    *sealed.last_mut().expect("it is sealed") ^= 1;
    let changed = database.execute(
        &format!("UPDATE refs SET value = ?2 WHERE {kept}"),
        (block.as_bytes(), sealed),
    );
    assert_eq!(changed.expect("the row is written over"), 1);
    let gone = database.execute(
        "DELETE FROM refs WHERE kind = 12 AND instr(key, ?1) > 0",
        [block.as_bytes()],
    );
    gone.expect("the journal is let go of");
    drop(database);

    start(local());
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 2);
    noticed("kept on this device can't be read, so it was not sent.");
    be_host_base::notices::clear();
    kill();
    start(local());
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 2);
    flush();
    assert_eq!(notices_about(""), [""; 0], "told again");
}
