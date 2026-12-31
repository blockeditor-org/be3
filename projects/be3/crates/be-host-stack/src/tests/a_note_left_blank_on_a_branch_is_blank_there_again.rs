use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// A note nobody has typed in has no content at all. What is typed in it on a draft stays there.
#[test]
fn a_note_left_blank_on_a_branch_is_blank_there_again() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, folder) = (versioned.checkout, versioned.folder);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(folder, be_type_workspace::FolderContent::CONTENT_TYPE);
    let blank = Uuid::new_v4();
    create(
        blank,
        be_type_text::TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(folder),
        be_block_content::BlockMetadata::named("Blank"),
        None,
        false,
    );
    assert!(made(change_child(
        folder,
        be_type_workspace::FolderContent::CONTENT_TYPE,
        be_block_content::ChildChange::Add(blank)
    )));
    flush_and_send();
    hold(blank, be_type_text::TextContent::CONTENT_TYPE);
    let on = |branch: &str, text: &str| {
        wait_until(&format!("shows {branch}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
                && text_of(shared, blank).as_deref() == Some(text)
        });
    };
    let to = |branch: &str| {
        let branch = branch.to_owned();
        version(checkout, VersionCommand::Switch { branch });
    };
    let description = "Blank".to_owned();
    version(checkout, VersionCommand::Finish { description });
    on(MAIN_BRANCH, "");
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft", "");
    type_text(blank, 0, "typed");
    flush_and_send();
    to(MAIN_BRANCH);
    on(MAIN_BRANCH, "");
    to("draft");
    on("draft", "typed");
}
