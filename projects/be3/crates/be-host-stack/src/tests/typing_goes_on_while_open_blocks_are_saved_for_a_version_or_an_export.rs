use be_block_repository::CheckoutContent;
use be_sdk_api::VersionCommand;

use super::*;

/// A version and an export have the open blocks saved first, which waits for the server: a silent
/// one holds up no edit.
#[test]
fn typing_goes_on_while_open_blocks_are_saved_for_a_version_or_an_export() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let versioned = start_versioning("hello\n");
    show_version(versioned.checkout, CheckoutContent::CONTENT_TYPE);
    wait_until("read the status", |shared| {
        settled(shared, versioned.checkout)
    });
    let typed = Uuid::new_v4();
    make(typed, CounterContent::CONTENT_TYPE);
    open(typed, CounterContent::CONTENT_TYPE);
    flush_and_send();
    let mut count = 0;
    let mut while_saving = |ask: &dyn Fn()| {
        add(typed, 1);
        count += 1;
        wait_for_count(typed, count);
        wait_until("the server ordered the edit", |shared| shared.owing > 0);
        let mut saving = harness.relay().count(seals_the_journal);
        harness
            .relay()
            .hold_requests_at(Arc::new(seals_the_journal));
        ask();
        let saves = runtime()
            .block_on(saving.wait_for(|saving| *saving > 0))
            .is_ok();
        assert!(saves, "it saves the open block");
        add(typed, 1);
        count += 1;
        wait_for_count(typed, count);
        harness.relay().hold_requests(false);
    };

    while_saving(&|| {
        let name = "draft".into();
        version(versioned.checkout, VersionCommand::CreateBranch { name });
    });
    wait_until("made the branch", |shared| {
        settled(shared, versioned.checkout)
    });
    flush_and_send();
    while_saving(&|| drop(files::export(versioned.note)));
}
