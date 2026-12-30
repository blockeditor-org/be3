use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// Undoing a step made on another branch than the one shown undoes it there: what someone works
/// on stays as it is.
#[test]
fn a_step_is_undone_on_its_branch_while_another_is_shown() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, note) = (versioned.checkout, versioned.note);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| {
        text_of(shared, note).is_some() && settled(shared, checkout)
    });
    let shows = |told: &str, branch: &str, text: &str, unsaved: [(&str, u32); 2]| {
        wait_until(told, |shared| {
            settled(shared, checkout)
                && text_of(shared, note).as_deref() == Some(text)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
                && version_status(shared, checkout).is_some_and(|status| {
                    status.error.is_none()
                        && unsaved.iter().all(|(name, count)| {
                            let row = status.branches.iter().find(|row| row.name == *name);
                            row.is_some_and(|row| row.unsaved == *count)
                        })
                })
        });
    };
    let switch = |branch: &str| {
        let branch = branch.to_owned();
        version(checkout, VersionCommand::Switch { branch });
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    let none = [(MAIN_BRANCH, 0), ("draft", 0)];
    shows("made the branch", "draft", "hello\n", none);
    switch(MAIN_BRANCH);
    shows("moved to main", MAIN_BRANCH, "hello\n", none);

    type_text(note, 5, " there");
    flush_and_send();
    let description = "There".to_owned();
    version(checkout, VersionCommand::Finish { description });
    wait_until("saved the change", |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout).is_some_and(|status| status.log.len() == 2)
    });
    let saved = with_shared(|shared| Some(version_status(shared, checkout)?.operations[0].id));
    let operation = saved.flatten().expect("the step is listed");
    switch("draft");
    shows("moved to the draft", "draft", "hello\n", none);
    type_text(note, 5, " draft");
    flush_and_send();

    version(checkout, VersionCommand::Undo { operation });
    let both = [(MAIN_BRANCH, 1), ("draft", 1)];
    shows("undid the save", "draft", "hello draft\n", both);
    switch(MAIN_BRANCH);
    shows(
        "the change is there again",
        MAIN_BRANCH,
        "hello there\n",
        both,
    );
    wait_until("main went back", |shared| {
        version_status(shared, checkout).is_some_and(|status| status.log.len() == 1)
    });
}
