use super::*;

use be_sdk_api::shell_types::{EditorNotice, ShellMessage};
use be_sdk_beui::{BlockHistory, BlockQuery};

/// What an editor of `block` tells of its edits made on `since`, which were lost.
fn told(test: &mut BeuiTest<ChildRoot>, block: Uuid, since: u8) -> Vec<EditorNotice> {
    let history = BlockHistory {
        lost_edits: Some(be_sdk_api::blocks::LostEdits {
            since: Some([since; 32]),
        }),
        ..Default::default()
    };
    test.set_histories([(block, history)]);
    test.run();
    test.take_shell_messages(|message| match message {
        ShellMessage::Notify(notice) => Some(notice.clone()),
        _ => None,
    })
}

/// The host says one that names what it said before no more (`EditorNotice::once`).
#[test]
fn lost_edits_are_told_of_by_an_editor_the_person_opened_and_named_by_the_commit_they_were_made_on()
{
    let block = Uuid::new_v4();
    let editing = || BeuiTest::editing(block);
    assert_eq!(
        told(&mut editing().unframed(), block, 1),
        [],
        "one placed in another, as a tile, says nothing"
    );
    let [first] = &told(&mut editing(), block, 1)[..] else {
        panic!("one opened says so");
    };
    assert!(first.failure && first.once.is_some());
    let again = told(&mut editing(), block, 1);
    assert_eq!(
        again[0].once, first.once,
        "opened again it is the same loss"
    );
    let next = told(&mut editing(), block, 2);
    assert_ne!(next[0].once, first.once, "a later one is another");

    let mut unnamed = editing();
    let own = BlockQuery::Block(block);
    unnamed.host().await_blocks(own);
    assert_eq!(told(&mut unnamed, block, 1), [], "its name is on its way");
    unnamed.host().fail_blocks(own, "Offline".to_owned());
    unnamed.run();
    assert_eq!(unnamed.take_reported_failures(), ["Some edits were lost."]);
}
