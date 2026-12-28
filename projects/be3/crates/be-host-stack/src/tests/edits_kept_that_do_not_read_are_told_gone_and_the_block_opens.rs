use super::*;

/// Edits not saved yet as the app was killed, kept in a form this build does not read, cost no more
/// than themselves: the block opens as it was saved, the person is told, once, and it takes edits.
#[test]
fn edits_kept_that_do_not_read_are_told_gone_and_the_block_opens() {
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let directory = harness.directory.join("local");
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
    kill();

    // Its journal and the edits kept for its replica (`Table::JournalEntry`, `Table::OpenEdit`),
    // in the form this build keeps edits in and damaged after.
    let changed = rusqlite::Connection::open(directory.join(crate::REFS_FILE))
        .and_then(|database| {
            database.execute(
                "UPDATE refs SET value = X'01ff' WHERE kind IN (12, 39) AND instr(key, ?1) > 0",
                [block.as_bytes()],
            )
        })
        .expect("the rows are damaged");
    assert!(changed > 0, "an edit was kept");

    let told = |shared: &Shared| {
        let error = shared.error.as_deref();
        error.is_some_and(|error| error.contains("so they are gone"))
    };
    start(local());
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("told that they are gone", told);
    wait_for_count(block, 2);
    add(block, 1);
    wait_for_count(block, 3);
    quit();

    start(local());
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 3);
    assert!(!with_shared(|shared| told(shared)), "it is told once");
}
