use super::*;

/// The first version of a note holds the edit the server never answered as the connection went.
#[test]
fn a_folder_versioned_as_the_connection_drops_holds_the_edit_made_before_it() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    for unanswered in Unanswered::EACH {
        let (note, repository) = (Uuid::new_v4(), Uuid::new_v4());
        make(note, be_type_text::TextContent::CONTENT_TYPE);
        make(
            repository,
            be_block_repository::RepositoryContent::CONTENT_TYPE,
        );
        open(note, be_type_text::TextContent::CONTENT_TYPE);
        show_version(
            repository,
            be_block_repository::RepositoryContent::CONTENT_TYPE,
        );
        wait_until("opened the note", |shared| {
            text_of(shared, note).is_some() && settled(shared, repository)
        });
        flush_and_send();

        unanswered.cut_off(&harness, || type_text(note, 0, "Oh\n"));
        let adopt = be_sdk_api::VersionCommand::Adopt { block_id: note };
        assert_eq!(version_done(repository, adopt), None);

        unanswered.back(&harness);
        eprintln!("{unanswered:?} BACK {:?}", text_elsewhere(&harness, note));
        let last = std::cell::RefCell::new(None);
        wait_until("showed the edit once", |shared| {
            let now = text_of(shared, note);
            if *last.borrow() != Some(now.clone()) {
                eprintln!("SHOWS {now:?}");
                *last.borrow_mut() = Some(now);
            }
            text_of(shared, note).as_deref() == Some("Oh\n")
        });
        let elsewhere = text_elsewhere(&harness, note);
        assert_eq!(elsewhere.as_deref(), Some("Oh\n"), "{unanswered:?}");
    }
}
