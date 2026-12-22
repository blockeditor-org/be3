use super::*;

/// The server refuses an edit to a block an editor has open. What this device sealed on that
/// edit goes aside with it, and the editor goes back to what the server has: what is typed on
/// reaches the server, as often as the person types, and nothing of it is set aside.
#[test]
fn an_open_editor_goes_on_from_the_servers_head_after_a_refusal() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();

    // Refused as this device is online, under no edit.
    set_name(block, Some("n".repeat(70 * 1024)));
    wait_until("set the refused name aside", |shared| {
        aside(shared, block) == 1
    });
    wait_until("opened again on the server's head", |shared| {
        settled_on(shared, block, 1)
    });
    add(block, 2);
    wait_for_count(block, 3);
    settles_at(&harness, block, 3);

    // An edit made before the replica left the refused commit may be sealed on it too.
    let before = crate::wait_until("read the unsent edits", |shared| Some(aside(shared, block)));

    // Refused once this device is back, under an edit it sealed on it.
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    set_name(block, Some("m".repeat(70 * 1024)));
    wait_until("kept the name", |shared| shared.waiting > 0);
    add(block, 10);
    wait_for_count(block, 13);
    flush();
    wait_until("sealed the edit on it", |shared| shared.waiting > 1);
    harness.relay().offline(false);
    retry_now();
    wait_until("set both aside", |shared| {
        aside(shared, block) == before + 2
    });
    wait_until("opened again on the server's head", |shared| {
        settled_on(shared, block, 3)
    });
    for expected in [23, 43] {
        add(block, 20);
        wait_for_count(block, expected);
        flush_and_send();
    }
    settles_at(&harness, block, 43);
    assert_eq!(
        crate::wait_until("read the unsent edits", |shared| Some(aside(shared, block))),
        before + 2,
        "nothing typed since is set aside"
    );

    // Sent again, they are refused again, and what the server took since stands.
    restore_unsent(block);
    wait_until("took them out of the unsent edits", |shared| {
        aside(shared, block) == 0
    });
    wait_until("set them aside again", |shared| {
        aside(shared, block) >= before + 2
    });
    settles_at(&harness, block, 43);
}

/// Whether the replica counts `expected`, on no commit set aside, and is joined.
fn settled_on(shared: &Shared, block: Uuid, expected: i64) -> bool {
    counted(shared, block) == Some(expected)
        && !shared.previewed.contains(&block)
        && shared.connected
}

/// The commits of `block` set aside among the unsent edits.
fn aside(shared: &Shared, block: Uuid) -> usize {
    shared
        .unsent
        .iter()
        .filter(|unsent| unsent.block == block)
        .map(|unsent| unsent.commits.len())
        .sum()
}
