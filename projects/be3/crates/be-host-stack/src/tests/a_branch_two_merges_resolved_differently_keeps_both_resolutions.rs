use super::*;

use be_sdk_api::VersionCommand;

/// Two merges of the same two branches, each changed further before it was saved, are merged
/// with each other: neither holds what the other changed.
#[test]
fn a_branch_two_merges_resolved_differently_keeps_both_resolutions() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("a\nb\nc\nd\ne\nf\ng\n");
    let (checkout, note) = (versioned.checkout, versioned.note);
    show_version(checkout, be_block_repository::CheckoutContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| text_of(shared, note).is_some());

    let run = |command, branch: &str, text: &str| {
        version(checkout, command);
        wait_until("the command is done", |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
                && text_of(shared, note).as_deref() == Some(text)
                && version_status(shared, checkout).is_some_and(|status| status.error.is_none())
        });
    };
    let create = |name: &str, text: &str| {
        run(
            VersionCommand::CreateBranch { name: name.into() },
            name,
            text,
        );
    };
    let switch = |branch: &str, text: &str| {
        let command = VersionCommand::Switch {
            branch: branch.into(),
        };
        run(command, branch, text);
    };
    let finish = |at: usize, typed: &str| {
        type_text(note, at, typed);
        flush_and_send();
        version(
            checkout,
            VersionCommand::Finish {
                description: typed.into(),
            },
        );
        wait_until("saved the change", |shared| {
            settled(shared, checkout)
                && version_status(shared, checkout).is_some_and(|status| {
                    status.error.is_none()
                        && status.changes.is_empty()
                        && status.log.first().is_some_and(|log| log.message == typed)
                })
        });
    };
    let merge = |other: &str, on: &str, text: &str| {
        let command = VersionCommand::Merge {
            branch: other.into(),
        };
        run(command, on, text);
    };

    let start = "a\nb\nc\nd\ne\nf\ng\n";
    create("left", start);
    finish(1, "1");
    let left = "a1\nb\nc\nd\ne\nf\ng\n";
    switch(be_block_repository::MAIN_BRANCH, start);
    create("right", start);
    finish(5, "2");

    let both = "a1\nb\nc2\nd\ne\nf\ng\n";
    switch("left", left);
    create("first", left);
    merge("right", "first", both);
    finish(11, "3");
    switch("left", left);
    create("second", left);
    merge("right", "second", both);
    finish(15, "4");

    merge("first", "second", "a1\nb\nc2\nd\ne3\nf\ng4\n");
}
