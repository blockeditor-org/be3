use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, ImportedBlock};
use be_sdk_test::HostCall;

use super::*;

/// A large file takes a while to bring in, and it is for the pick it was chosen in: closed meanwhile,
/// the picker goes out of sight and answers once the block is there.
#[test]
fn an_import_goes_on_once_the_picker_closes_and_answers_the_pick() {
    let (beside, _) = editor();
    let importing = || {
        let mut fixture = picking(&beside, filter(), BlockParent::Block(Uuid::new_v4()));
        fixture.settle();
        fixture.test.take_requests();
        fixture.test.click("picker.new.import");
        fixture.settle();
        let asked = fixture.test.take_requests().into_iter();
        let mut asked = asked.filter_map(|call| match call {
            HostCall::ImportBlocks { reply, .. } => Some(reply),
            _ => None,
        });
        let reply = asked.next().expect("the host is asked for a file");
        (fixture, reply)
    };

    let (mut fixture, reply) = importing();
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();
    assert!(!fixture.test.shown("picker.search"), "the list is closed");
    assert!(
        fixture.test.take_picked().is_empty(),
        "and answers nothing until the block is there"
    );
    let block_id = Uuid::new_v4();
    let imported = ImportedBlock {
        block_id,
        block_type: SHOWN_TYPE,
        name: None,
    };
    fixture.test.answer(reply, Ok(Some(imported)));
    fixture.settle();
    let picked = fixture.test.take_picked();
    assert!(
        matches!(picked.as_slice(), [Ok(Some(picked))] if picked.block_id == block_id),
        "answered {picked:?}"
    );

    // What placed it asks it the same way when its page goes out of sight or asks for another.
    let (mut fixture, reply) = importing();
    fixture.test.dismiss();
    fixture.settle();
    assert!(!fixture.test.shown("picker.search"));
    assert!(fixture.test.take_picked().is_empty());
    fixture.test.answer(reply, Ok(None));
    fixture.settle();
    assert_eq!(
        fixture.test.take_picked(),
        [Ok(None)],
        "with no file chosen nothing is picked"
    );
}
