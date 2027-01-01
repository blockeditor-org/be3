use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// Work begun on the wrong branch goes along to a new one. Undoing the new branch puts the change
/// back, unless the branch it came from has another by then: it stays listed, and saving it makes
/// the branch again.
#[test]
fn a_new_branch_takes_the_change_along_and_undoing_it_loses_none() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, note) = (versioned.checkout, versioned.note);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| {
        text_of(shared, note).is_some() && settled(shared, checkout)
    });
    // Each branch listed, whether it has a version, and how many changes are not in one.
    let shows = |told: &str, branch: &str, text: &str, rows: &[(&str, bool, u32)]| {
        wait_until(told, |shared| {
            settled(shared, checkout)
                && text_of(shared, note).as_deref() == Some(text)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
                && version_status(shared, checkout).is_some_and(|status| {
                    let listed = status.branches.iter();
                    status.error.is_none()
                        && listed
                            .map(|row| (row.name.as_str(), row.head.is_some(), row.unsaved))
                            .collect::<std::collections::BTreeSet<_>>()
                            == rows.iter().copied().collect()
                })
        });
    };
    let make = || {
        let name = "draft".to_owned();
        version(checkout, VersionCommand::CreateBranch { name });
    };
    let undo = |told: &str| {
        let made = with_shared(|shared| {
            let steps = &version_status(shared, checkout)?.operations;
            let made = steps.iter().find(|step| step.description.contains(told))?;
            Some(made.id)
        });
        let operation = made.flatten().expect("the step is listed");
        version(checkout, VersionCommand::Undo { operation });
    };

    type_text(note, 5, " there");
    flush_and_send();
    make();
    let taken = [(MAIN_BRANCH, true, 0), ("draft", true, 1)];
    shows("took the change along", "draft", "hello there\n", &taken);
    undo("Made the branch draft");
    let back = [(MAIN_BRANCH, true, 1)];
    shows("put the change back", MAIN_BRANCH, "hello there\n", &back);

    // Also where the branch it came from is shown again by then, with no change of its own.
    let switch = |branch: &str| {
        let branch = branch.to_owned();
        version(checkout, VersionCommand::Switch { branch });
    };
    make();
    shows("took it along once more", "draft", "hello there\n", &taken);
    switch(MAIN_BRANCH);
    shows("main has none", MAIN_BRANCH, "hello\n", &taken);
    undo("Made the branch draft");
    shows(
        "put it back where main is shown",
        MAIN_BRANCH,
        "hello there\n",
        &back,
    );

    make();
    shows("took it along again", "draft", "hello there\n", &taken);
    switch(MAIN_BRANCH);
    shows("main is as saved", MAIN_BRANCH, "hello\n", &taken);
    type_text(note, 5, " main");
    flush_and_send();
    undo("Made the branch draft");
    let kept = [(MAIN_BRANCH, true, 1), ("draft", false, 1)];
    shows("left both changes", MAIN_BRANCH, "hello main\n", &kept);

    switch("draft");
    shows(
        "shows the change with no branch",
        "draft",
        "hello there\n",
        &kept,
    );
    let description = "There".to_owned();
    version(checkout, VersionCommand::Finish { description });
    let saved = [(MAIN_BRANCH, true, 1), ("draft", true, 0)];
    shows("made the branch again", "draft", "hello there\n", &saved);
}
