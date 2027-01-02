use super::*;

use be_block_content::ChildChange;

/// A block the other branch lacks leaves the tree as that is switched to, and comes back as the
/// version kept of it: with the edit the server never answered as the connection went.
#[test]
fn a_branch_switched_away_from_as_the_connection_drops_holds_the_edit_made_before_it() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let versioned = start_on_a_branch("hello\n");
    let added = Uuid::new_v4();
    create(
        added,
        be_type_text::TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(versioned.folder),
        be_block_content::BlockMetadata::named("Added"),
        Some(be_type_text::TextBlock::of("new\n").written()),
        false,
    );
    assert!(made(change_child(
        versioned.folder,
        be_type_workspace::FolderContent::CONTENT_TYPE,
        ChildChange::Add(added),
    )));
    flush_and_send();
    let done = |command| assert_eq!(version_done(versioned.checkout, command), None);
    done(finish_as("Added a note"));
    let mut expected = "new\n".to_owned();
    for unanswered in Unanswered::EACH {
        let shows = |text: &str| {
            open(added, be_type_text::TextContent::CONTENT_TYPE);
            wait_until("showed the text", |shared| {
                text_of(shared, added).as_deref() == Some(text)
            });
        };
        shows(&expected);
        let line = format!("{unanswered:?}\n");
        expected.insert_str(0, &line);
        unanswered.cut_off(&harness, || type_text(added, 0, &line));
        close_away(added);
        done(switch_to(be_block_repository::MAIN_BRANCH));
        done(switch_to("draft"));
        shows(&expected);

        unanswered.back(&harness);
        shows(&expected);
        let elsewhere = text_elsewhere(&harness, added);
        assert_eq!(elsewhere.as_ref(), Some(&expected), "{unanswered:?}");
    }
}
