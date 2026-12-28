use super::*;

/// What a local account keeps of a block is nowhere else: where it does not read, that block says
/// it is damaged, at each start, and the account's others open.
#[test]
fn a_block_whose_kept_head_does_not_read_is_told_damaged_alone() {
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
    let (damaged, other) = (Uuid::new_v4(), Uuid::new_v4());
    for block in [damaged, other] {
        make(block, CounterContent::CONTENT_TYPE);
        open(block, CounterContent::CONTENT_TYPE);
        add(block, 2);
        wait_for_count(block, 2);
    }
    flush();
    wait_until("saved what was made", |shared| {
        shared.waiting == 0 && !shared.draining
    });
    stop();

    // The head the device keeps of it (`Table::Head`).
    let changed = rusqlite::Connection::open(directory.join(crate::REFS_FILE))
        .and_then(|database| {
            database.execute(
                "UPDATE refs SET value = X'ff' WHERE kind = 2 AND instr(key, ?1) > 0",
                [damaged.as_bytes()],
            )
        })
        .expect("the row is damaged");
    assert_eq!(changed, 1);

    for _ in 0..2 {
        start(local());
        open(damaged, CounterContent::CONTENT_TYPE);
        wait_until("told the block is damaged", |shared| {
            let told = shared.unreadable.get(&damaged);
            told.is_some_and(|told| told.damaged && !told.gone)
        });
        open(other, CounterContent::CONTENT_TYPE);
        wait_for_count(other, 2);
        stop();
    }
}
