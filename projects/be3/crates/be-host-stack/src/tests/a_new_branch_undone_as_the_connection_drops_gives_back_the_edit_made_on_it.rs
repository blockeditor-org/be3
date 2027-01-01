use super::*;

/// Undoing a new branch shows the one it was made from while the server has yet to answer an edit
/// made on it, the connection gone: the edit comes along, and online again is there once.
#[test]
fn a_new_branch_undone_as_the_connection_drops_gives_back_the_edit_made_on_it() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let versioned = start_on_a_branch("hello\n");
    let shows = |branch: &str, text: &str| {
        wait_until("showed the text", |shared| {
            settled(shared, versioned.checkout)
                && text_of(shared, versioned.note).as_deref() == Some(text)
                && checkout_state(shared, versioned.checkout)
                    .is_some_and(|state| state.branch == branch)
        });
    };
    let done = |command| assert_eq!(version_done(versioned.checkout, command), None);
    let mut expected = "hello\n".to_owned();
    for unanswered in Unanswered::EACH {
        shows("draft", &expected);
        flush_and_send();
        let line = format!("{unanswered:?}\n");
        expected.insert_str(0, &line);
        unanswered.cut_off(&harness, || type_text(versioned.note, 0, &line));
        let operation = with_shared(|shared| {
            let steps = &version_status(shared, versioned.checkout)?.operations;
            let made = steps
                .iter()
                .find(|step| step.description.contains("Made the branch"))?;
            Some(made.id)
        });
        let operation = operation.flatten().expect("the branch is listed");
        done(be_sdk_api::VersionCommand::Undo { operation });
        shows(be_block_repository::MAIN_BRANCH, &expected);

        unanswered.back(&harness);
        shows(be_block_repository::MAIN_BRANCH, &expected);
        let elsewhere = text_elsewhere(&harness, versioned.note);
        assert_eq!(elsewhere.as_ref(), Some(&expected), "{unanswered:?}");
        let name = "draft".to_owned();
        done(be_sdk_api::VersionCommand::CreateBranch { name });
    }
}
