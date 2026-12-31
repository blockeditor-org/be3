use super::*;

use be_sdk_api::{ConflictSide, VersionCommand};

#[test]
fn a_conflicting_edit_keeps_every_side_until_one_is_chosen() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let second = second_checkout(&versioned);
    let note = copy_of(versioned.note, second);
    show_version(
        versioned.checkout,
        be_block_repository::CheckoutContent::CONTENT_TYPE,
    );
    show_version(second, be_block_repository::CheckoutContent::CONTENT_TYPE);
    hold(versioned.note, be_type_text::TextContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened both notes", |shared| {
        text_of(shared, versioned.note).is_some() && text_of(shared, note).is_some()
    });

    type_text(versioned.note, 5, " there");
    type_text(note, 5, " world");
    flush_and_send();
    version(
        versioned.checkout,
        VersionCommand::Finish {
            description: "There".into(),
        },
    );
    wait_until("saw the other checkout fall behind", |shared| {
        version_status(shared, second).is_some_and(|status| status.behind)
    });
    version(second, VersionCommand::Update);
    wait_until("recorded the conflict", |shared| {
        settled(shared, second)
            && checkout_state(shared, second).is_some_and(|state| state.conflicts.len() == 1)
    });

    let conflict = with_shared(|shared| checkout_state(shared, second))
        .flatten()
        .map(|state| (*state.conflicts[0]).clone())
        .expect("the conflict is recorded");
    assert_eq!(conflict.block, note);
    assert_eq!(conflict.kind, be_block_repository::ConflictKind::Content);
    let sides = [conflict.base, conflict.ours, conflict.theirs]
        .map(|side| Uuid::from(side.expect("every side was kept")));
    for side in sides {
        hold(side, be_type_text::TextContent::CONTENT_TYPE);
    }
    wait_until("opened every side", |shared| {
        sides.iter().all(|side| text_of(shared, *side).is_some())
    });
    assert_eq!(
        with_shared(|shared| sides.map(|side| text_of(shared, side))),
        Some([
            Some("hello\n".to_owned()),
            Some("hello world\n".to_owned()),
            Some("hello there\n".to_owned()),
        ])
    );

    version(
        second,
        VersionCommand::Finish {
            description: "Brought in the other edit".into(),
        },
    );
    wait_until("saved the change with its clash recorded", |shared| {
        settled(shared, second)
            && version_status(shared, second).is_some_and(|status| {
                status.error.is_none()
                    && status.log.first().is_some_and(|saved| {
                        saved.message == "Brought in the other edit" && saved.conflicted
                    })
                    && status
                        .working
                        .as_ref()
                        .is_some_and(|working| working.conflicted)
            })
    });
    assert_eq!(
        with_shared(|shared| checkout_state(shared, second).map(|state| state.conflicts.len())),
        Some(Some(1)),
        "the clash comes along into the next change until it is sorted out"
    );

    version(
        second,
        VersionCommand::Resolve {
            block_id: note,
            take: ConflictSide::Theirs,
        },
    );
    wait_until("took their side", |shared| {
        text_of(shared, note).as_deref() == Some("hello there\n")
            && checkout_state(shared, second).is_some_and(|state| state.conflicts.is_empty())
    });
    let shown = with_shared(|shared| {
        let children = shared.graph.query(Query::Children(second));
        let children = children.into_iter().map(|node| node.id);
        children.filter(|child| sides.contains(child)).count()
    });
    assert_eq!(shown, Some(0), "nothing lists the versions of the clash");
}
