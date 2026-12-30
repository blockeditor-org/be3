use super::*;

use be_sdk_api::VersionCommand;

/// A change not saved that conflicts on another branch reads as typed once the switch is undone,
/// and conflicts and reads so again as it goes on. Saved on the other branch, it is that one's,
/// and the first says what it did before.
#[test]
fn a_switch_undone_and_a_change_saved_elsewhere_leave_each_branch_as_it_was() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let checkout = versioned.checkout;
    show_version(checkout, be_block_repository::CheckoutContent::CONTENT_TYPE);
    open(versioned.note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| {
        text_of(shared, versioned.note).is_some() && settled(shared, checkout)
    });
    let name = "draft".to_owned();
    version_done(checkout, VersionCommand::CreateBranch { name });
    type_text(versioned.note, 5, " there");
    flush_and_send();
    let description = "On the draft".to_owned();
    version_done(checkout, VersionCommand::Finish { description });
    type_text(versioned.note, 11, ", you");
    flush_and_send();
    let switch = |branch: &str| {
        let branch = branch.to_owned();
        version_done(checkout, VersionCommand::Switch { branch });
        flush_and_send();
    };
    let conflicts = || {
        with_shared(|shared| checkout_state(shared, checkout).map(|state| state.conflicts.len()))
            .flatten()
    };
    let typed = || {
        wait_until("showed the edit as typed", |shared| {
            text_of(shared, versioned.note).as_deref() == Some("hello there, you\n")
        });
        assert_eq!(conflicts(), Some(0));
    };

    switch(be_block_repository::MAIN_BRANCH);
    assert_eq!(conflicts(), Some(1));
    let operation = with_shared(|shared| {
        let status = version_status(shared, checkout)?;
        let switched = &status.operations.first()?;
        Some(switched.id)
    });
    let operation = operation.flatten().expect("the switch was recorded");
    version_done(checkout, VersionCommand::Undo { operation });
    typed();
    switch(be_block_repository::MAIN_BRANCH);
    assert_eq!(conflicts(), Some(1));
    switch("draft");
    typed();

    switch(be_block_repository::MAIN_BRANCH);
    let take = be_sdk_api::ConflictSide::Ours;
    let block_id = versioned.note;
    version_done(checkout, VersionCommand::Resolve { block_id, take });
    typed();
    let description = "On main".to_owned();
    version_done(checkout, VersionCommand::Finish { description });
    switch("draft");
    wait_until("showed what the draft says", |shared| {
        text_of(shared, versioned.note).as_deref() == Some("hello there\n")
    });
    assert_eq!(conflicts(), Some(0));
}
