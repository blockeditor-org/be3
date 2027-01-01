use be_block_commit::CommitId;
use be_block_content::be_block_model::ObjectId;
use be_block_repository::{Checkout, CheckoutContent};
use be_sdk_api::VersionCommand;

use super::*;

/// An edit of the very block a version command holds goes past it: the command writes over the head
/// it finds then, and the open replica takes what it wrote, so both are kept.
#[test]
fn an_edit_of_the_checkout_a_version_command_writes_is_kept() {
    let harness = Harness::relayed();
    harness.connect();
    let versioned = start_versioning("hello\n");
    show_version(versioned.checkout, CheckoutContent::CONTENT_TYPE);
    hold(versioned.checkout, CheckoutContent::CONTENT_TYPE);
    let mut editor = Editor::<CheckoutContent>::attach(versioned.checkout);
    editor.wait("was sent the checkout", |_| true);
    let mut noted = Vec::new();
    let mut note = |sealed: bool| {
        let id = Uuid::new_v4();
        let commit = CommitId::from_hash(be_lib_parts::Hash::from_bytes([noted.len() as u8; 32]));
        editor.operate(
            Checkout::CLEAN
                .put(ObjectId::ROOT, &id, Some(&Some(commit)))
                .into(),
        );
        editor.wait("shows the edit", |held| held.root().clean.contains_key(&id));
        if sealed {
            flush();
        }
        noted.push(id);
    };

    for sealed in [true, false] {
        let branch = format!("draft {sealed}");
        harness.relay().hold_requests(true);
        version(
            versioned.checkout,
            VersionCommand::CreateBranch {
                name: branch.clone(),
            },
        );
        wait_until("the lane has the command", |shared| shared.serving == 1);
        note(sealed);
        harness.relay().hold_requests(false);
        wait_until("moved onto the new branch", |shared| {
            settled(shared, versioned.checkout)
                && checkout_state(shared, versioned.checkout)
                    .is_some_and(|state| state.branch == branch)
        });
    }
    flush_and_send();
    let held = with_shared(|shared| checkout_state(shared, versioned.checkout)).flatten();
    let held = held.expect("the checkout is shown");
    for id in noted {
        assert!(held.clean.contains_key(&id), "an edit was lost");
    }
}
