use super::*;

/// A change saved while the server has yet to answer an edit holds it, though the connection
/// went: what a person typed is theirs whatever the server took. The branch switched to lacks it,
/// the one switched back to has it, and back online each is there once, on every device.
#[test]
fn a_change_saved_as_the_connection_drops_holds_the_edit_made_before_it() {
    let began = std::time::Instant::now();
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let versioned = start_on_a_branch("hello\n");
    let shows = |text: &str| {
        wait_until("showed the text", |shared| {
            text_of(shared, versioned.note).as_deref() == Some(text)
        });
    };
    let done = |command| assert_eq!(version_done(versioned.checkout, command), None);
    let mut expected = "hello\n".to_owned();
    for (change, unanswered) in Unanswered::EACH.into_iter().enumerate() {
        let line = format!("{unanswered:?}\n");
        expected.insert_str(0, &line);
        unanswered.cut_off(&harness, || type_text(versioned.note, 0, &line));
        eprintln!("T1 {:?}", began.elapsed());
        shows(&expected);
        done(finish_as(&line));
        eprintln!("T2 {:?}", began.elapsed());
        wait_until("saved all there is", |shared| {
            version_status(shared, versioned.checkout).is_some_and(|status| {
                status.log.len() == change + 2 && status.changes.is_empty()
            })
        });
        done(switch_to(be_block_repository::MAIN_BRANCH));
        eprintln!("T3 {:?}", began.elapsed());
        shows("hello\n");
        done(switch_to("draft"));
        eprintln!("T4 {:?}", began.elapsed());
        shows(&expected);

        unanswered.back(&harness);
        eprintln!("T5 {:?}", began.elapsed());
        shows(&expected);
        wait_until("listed nothing the change lacks", |shared| {
            version_status(shared, versioned.checkout)
                .is_some_and(|status| status.changes.is_empty())
        });
        let elsewhere = text_elsewhere(&harness, versioned.note);
        assert_eq!(elsewhere.as_ref(), Some(&expected), "{unanswered:?}");
    }
}
