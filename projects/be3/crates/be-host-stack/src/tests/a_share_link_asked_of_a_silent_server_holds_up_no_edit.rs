use super::*;

#[test]
fn a_share_link_asked_of_a_silent_server_holds_up_no_edit() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let shared = Uuid::new_v4();
    make(shared, CounterContent::CONTENT_TYPE);
    let counter = Uuid::new_v4();
    make(counter, CounterContent::CONTENT_TYPE);
    open(counter, CounterContent::CONTENT_TYPE);
    add(counter, 1);
    wait_for_count(counter, 1);
    flush_and_send();

    harness.relay().stall();
    let links = list_share_links(shared);
    let made = make_contact_link(None);
    add(counter, 2);
    wait_for_count(counter, 3);
    assert!(
        status().connected,
        "the edit waited for the share links on the silent server"
    );

    harness.relay().cut();
    let runtime = runtime();
    assert!(runtime.block_on(links).is_err());
    let _ = runtime.block_on(made);
}
