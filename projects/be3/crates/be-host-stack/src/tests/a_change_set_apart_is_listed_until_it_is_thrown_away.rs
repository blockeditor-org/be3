use super::*;

use be_block_content::be_block_model::BlockRef;
use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// What two devices changed on one branch, apart, is kept twice (`Checkout::merge_in`): one with
/// the branch, the other beside it. It can be shown, and thrown away, and undoing that brings it
/// back. One that holds the same as the branch's is let go of as that is sealed.
#[test]
fn a_change_set_apart_is_listed_until_it_is_thrown_away() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, note) = (versioned.checkout, versioned.note);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    let shows = |told: &str, text: &str, rows: &[(&str, u32)]| {
        wait_until(told, |shared| {
            settled(shared, checkout)
                && text_of(shared, note).as_deref() == Some(text)
                && version_status(shared, checkout).is_some_and(|status| {
                    let listed = status.branches.iter();
                    let listed = listed.map(|row| (row.name.as_str(), row.unsaved));
                    status.error.is_none() && listed.collect::<Vec<_>>() == rows
                })
        });
    };
    let on = |branch: &str| {
        wait_until(&format!("moved to {branch}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
    };
    let switch = |branch: &str| {
        let step = VersionCommand::Switch {
            branch: branch.to_owned(),
        };
        version(checkout, step);
        on(branch);
    };
    shows("opened the note", "hello\n", &[(MAIN_BRANCH, 0)]);
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft");
    shows(
        "made the branch",
        "hello\n",
        &[("draft", 0), (MAIN_BRANCH, 0)],
    );
    switch(MAIN_BRANCH);
    shows(
        "moved to main",
        "hello\n",
        &[("draft", 0), (MAIN_BRANCH, 0)],
    );
    let empty = with_shared(|shared| checkout_state(shared, checkout)?.change("draft"));
    switch("draft");
    shows("moved back", "hello\n", &[("draft", 0), (MAIN_BRANCH, 0)]);
    let again = with_shared(|shared| checkout_state(shared, checkout)?.change("draft"));
    assert_eq!(
        empty, again,
        "a move writes no commit that says nothing new"
    );

    let edits = |text: &str| {
        type_text(note, 5, text);
        flush_and_send();
        switch(MAIN_BRANCH);
    };
    // As another device's rewrite of the draft's change is merged in: one that holds what
    // `change` does.
    let set_apart = |change: be_block_commit::CommitId| {
        let twin = runtime().block_on(async {
            let peer = harness.outside_peer().await;
            let head = peer.remote_head(checkout).await.expect("the head is read");
            let content = peer.open::<CheckoutContent>(checkout).await;
            let mut state = content.expect("it opens").expect("it has content").root();
            let BlockRef(repository) = state.repository.expect("it has a repository");
            let mut commit = peer.load_reached(change).await.expect("the change is read");
            commit.time += 1;
            let key = peer.sealing_key(repository).await.expect("it is written");
            let twin = peer.commits().put(key, &commit).expect("it is kept");
            peer.hold(repository, &[twin.hash()], be_block_protocol::Hold::Lasting)
                .await
                .expect("the server takes it");
            let beside = be_block_repository::apart("draft", twin);
            state.set_change(&beside, Some(twin));
            peer.save(checkout, &CheckoutContent::new(&state), head)
                .await
                .expect("the checkout is saved")
                .published()
                .expect("nothing else moved it");
            twin
        });
        let beside = be_block_repository::apart("draft", twin);
        wait_until("heard of the second", |shared| {
            checkout_state(shared, checkout).is_some_and(|state| state.change(&beside).is_some())
        });
        beside
    };
    let draft = || {
        let held = with_shared(|shared| checkout_state(shared, checkout)?.change("draft"));
        held.flatten().expect("the draft has a change")
    };
    let one = [("draft", 1), (MAIN_BRANCH, 0)];
    edits(" there");
    let first = draft();
    let second = set_apart(first);
    let both = [("draft", 1), (MAIN_BRANCH, 0), (second.as_str(), 1)];
    shows("lists the second", "hello\n", &both);
    switch("draft");
    switch(MAIN_BRANCH);
    shows("let go of the same one", "hello\n", &one);

    switch("draft");
    edits(" again");
    let second = set_apart(first);
    let both = [("draft", 1), (MAIN_BRANCH, 0), (second.as_str(), 1)];
    shows("lists both, now they differ", "hello\n", &both);
    switch(&second);
    shows("shows the second", "hello there\n", &both);
    switch(MAIN_BRANCH);
    shows("left the second", "hello\n", &both);

    let undo = || {
        let step = with_shared(|shared| Some(version_status(shared, checkout)?.operations[0].id));
        let operation = step.flatten().expect("the step is listed");
        version(checkout, VersionCommand::Undo { operation });
    };
    type_text(note, 6, "\nmain\n");
    flush_and_send();
    let description = "Main".to_owned();
    version(checkout, VersionCommand::Finish { description });
    let main = "hello\n\nmain\n";
    shows("saved main", main, &both);
    switch("draft");
    let branch = MAIN_BRANCH.to_owned();
    version(checkout, VersionCommand::Merge { branch });
    wait_until("combined main in", |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout)
                .and_then(|status| status.working.as_ref())
                .is_some_and(|working| working.parents.len() == 2)
    });
    undo();
    // Both are the same change to the history: the one it was done to is put back.
    shows("undid that", "hello again there\n", &both);
    switch(MAIN_BRANCH);

    let branch = second.clone();
    version(checkout, VersionCommand::Discard { branch });
    shows("threw the second away", main, &one);
    undo();
    shows("brought the second back", main, &both);
    switch(&second);
    shows("shows the second again", "hello there\n", &both);

    let branch = "draft".to_owned();
    version(checkout, VersionCommand::Discard { branch });
    wait_until("refused to throw a branch's change away", |shared| {
        version_status(shared, checkout)
            .is_some_and(|status| !status.busy && status.error.is_some())
    });
}
