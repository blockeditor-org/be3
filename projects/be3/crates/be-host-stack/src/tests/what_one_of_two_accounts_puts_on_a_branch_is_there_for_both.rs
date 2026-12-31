use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;
use be_type_workspace::FolderContent;

/// Has notes found by name.
const TEXT_TYPE: [(&str, &str); 1] = [(
    "text.json",
    r#"{"id": "test.text", "name": "Text", "version": "0.1.0", "entry_point": "text.wasm",
        "block_types": {"note": {"id": "6f4d8f85-7991-4cdf-ae41-b52630df014b",
            "display_name": "Text", "icon": "\ue0cc", "color": [0, 0, 0],
            "module": "note_types.wasm"}}}"#,
)];

/// Two accounts share a checkout. One made a note on a branch, and both show another branch and
/// that one again, one after the other: the note is the one that was made, for both.
#[test]
fn what_one_of_two_accounts_puts_on_a_branch_is_there_for_both() {
    let _types = be_host_staged::install_for_testing(&TEXT_TYPE);
    let harness = Harness::start();
    let personal = harness.personal();
    let sharer = sharer(&harness);
    let place = folder_shared_by(&sharer, harness.account);
    let place = be_block_graph::BlockParent::Block(place);
    let versioned = start_versioning_in(place, "hello\n");
    let (checkout, folder) = (versioned.checkout, versioned.folder);
    let text_type = be_type_text::TextContent::CONTENT_TYPE;
    let show = || {
        show_version(checkout, CheckoutContent::CONTENT_TYPE);
        hold(folder, FolderContent::CONTENT_TYPE);
    };
    show();
    let listed = |shared: &Shared| {
        let held = shared.blocks.get(&folder)?;
        let held = FolderContent::decode(held.bytes()).ok()?;
        Some(held.root().blocks())
    };
    let on = |branch: &str, notes: &[Uuid]| {
        wait_until(&format!("shows {branch} with {notes:?}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
                && listed(shared).as_deref() == Some(notes)
        });
        let error = with_shared(|shared| version_status(shared, checkout)?.error.clone());
        assert_eq!(error.flatten(), None);
        flush_and_send();
    };
    let to = |branch: &str, notes: &[Uuid]| {
        let step = branch.to_owned();
        version(checkout, VersionCommand::Switch { branch: step });
        on(branch, notes);
    };
    let them = || {
        quit();
        start(sharer.someone.config(&harness, personal));
        show();
    };
    let us = || {
        quit();
        harness.start_in(personal);
        show();
    };
    let both = |note: Uuid| [versioned.note, note];
    let make = |block, parent, name, text: &str| {
        let written = be_type_text::TextBlock::of(text).written();
        let named = be_block_content::BlockMetadata::named(name);
        create(block, text_type, parent, named, Some(written), false);
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft", &[versioned.note]);

    them();
    on("draft", &[versioned.note]);
    let note = Uuid::new_v4();
    let within = be_block_graph::BlockParent::Block(folder);
    make(note, within, "Theirs", "plums\n");
    let listing = be_block_content::ChildChange::Add(note);
    let of = FolderContent::CONTENT_TYPE;
    assert!(made(change_child(folder, of, listing)));
    on("draft", &both(note));

    us();
    on("draft", &both(note));
    to(MAIN_BRANCH, &[versioned.note]);
    // The checkout is written again since, and still doesn't name the note.
    let name = "other".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("other", &[versioned.note]);
    let deleted = Uuid::new_v4();
    make(
        deleted,
        be_block_graph::BlockParent::Root,
        "Deleted",
        "gone\n",
    );
    set_parent(deleted, be_block_graph::BlockParent::Detached);
    flush_and_send();
    // Neither here nor on a device that knows of no checkout.
    let lists_what_was_deleted = || {
        ask_for(vec![Query::Detached]);
        wait_until("lists what was deleted", |shared| {
            let found = shared.graph.query(Query::Detached);
            let found: Vec<Uuid> = found.iter().map(|node| node.id).collect();
            assert!(!found.contains(&note), "the note was not deleted");
            found == [deleted] && shared.busy(true).is_empty()
        });
        wait_until("finds what is there by name", |shared| {
            let find = |text: &str| {
                let ask = crate::search::SearchAsk {
                    text: text.to_owned(),
                    within: None,
                    types: Vec::new(),
                    most: 50,
                };
                let found = crate::names::found(shared, &ask).blocks.into_iter();
                found.map(|block| block.block_id).collect::<Vec<_>>()
            };
            find("note").contains(&versioned.note) && find("theirs").is_empty()
        });
    };
    lists_what_was_deleted();
    quit();
    let mut fresh = harness.config(harness.directory.join("fresh"));
    fresh.organization = personal;
    start(fresh);
    lists_what_was_deleted();
    us();
    on("other", &[versioned.note]);
    to("draft", &both(note));

    them();
    to(MAIN_BRANCH, &[versioned.note]);
    // They type in it all the same, as on a device that had yet to hear of that.
    sharer.runtime.block_on(async {
        let head = sharer.peer.remote_head(note).await.expect("it is read");
        let edited = be_type_text::TextBlock::of("plums and pears\n");
        let saved = sharer.peer.save(note, &edited, head).await;
        saved
            .expect("it is saved")
            .published()
            .expect("it is newer");
    });
    on(MAIN_BRANCH, &both(note));

    us();
    on(MAIN_BRANCH, &both(note));
    hold(note, text_type);
    wait_until("reads what they typed", |shared| {
        text_of(shared, note).as_deref() == Some("plums and pears\n")
    });
}
