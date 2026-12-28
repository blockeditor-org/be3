use super::*;

/// An editor attached to a block whose replica must join its session opens it beside the
/// worker's commands (`Replicas::open_beside`): on a connection that silently stopped answering,
/// the join never comes, and a command queued behind the attach (an edit of another block) is
/// carried out all the same, with the stopped clock never moved. Once `EARLY_OPEN` passes on it,
/// the block opens from what this device holds.
#[test]
fn a_command_behind_an_attach_whose_join_goes_unanswered_is_carried_out_meanwhile() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect_personal();
    let saved = Uuid::new_v4();
    make(saved, CounterContent::CONTENT_TYPE);
    open(saved, CounterContent::CONTENT_TYPE);
    add(saved, 4);
    wait_for_count(saved, 4);
    flush();
    close(saved);
    wait_until("closed the counter", |shared| {
        !shared.blocks.contains_key(&saved)
    });
    let other = Uuid::new_v4();
    make(other, CounterContent::CONTENT_TYPE);
    open(other, CounterContent::CONTENT_TYPE);
    add(other, 1);
    wait_for_count(other, 1);

    let mut joins = harness.relay().count(|method, args| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                .is_some_and(|asked| {
                    matches!(asked.query, be_block_protocol::Query::Session { .. })
                })
    });
    harness.relay().stall_at_next_request();
    let mut editor = Editor::<CounterContent>::attach(saved);
    runtime()
        .block_on(joins.wait_for(|joins| *joins > 0))
        .expect("attaching asked to join the block's session");
    add(other, 2);
    wait_for_count(other, 3);
    assert!(
        crate::wait_until("read the stack", |shared| Some(
            !shared.blocks.contains_key(&saved)
        )),
        "the block waits for its join, unanswered, while the command behind it was carried out"
    );

    harness.clock.advance(be_block_type_host::EARLY_OPEN);
    editor.wait("the block opens from what this device holds", |counter| {
        counter.root().value() == 4
    });
}
