use super::*;

/// The edits of a block closed as the connection went, one the server never answered and one it
/// was never sent, are in a change saved offline.
#[test]
fn a_change_saved_offline_holds_the_edits_of_a_block_closed_since() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let versioned = start_on_a_branch("hello\n");
    let mut expected = "hello\n".to_owned();
    for (change, unanswered) in Unanswered::EACH.into_iter().enumerate() {
        open(versioned.note, be_type_text::TextContent::CONTENT_TYPE);
        wait_until("opened the note", |shared| {
            text_of(shared, versioned.note).as_ref() == Some(&expected)
        });
        let line = format!("{unanswered:?}\n");
        unanswered.cut_off(&harness, || type_text(versioned.note, 0, &line));
        type_text(versioned.note, 0, "later\n");
        expected = format!("later\n{line}{expected}");
        close_away(versioned.note);
        let saved = version_done(versioned.checkout, finish_as(&line));
        assert_eq!(saved, None);
        wait_until("saved all there is", |shared| {
            version_status(shared, versioned.checkout).is_some_and(|status| {
                status.log.len() == change + 2 && status.changes.is_empty()
            })
        });

        unanswered.back(&harness);
        let elsewhere = text_elsewhere(&harness, versioned.note);
        assert_eq!(elsewhere.as_ref(), Some(&expected), "{unanswered:?}");
    }
}
