use be_sdk_beui::beui::styled::LOADING_GRACE;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, ImportedBlock};
use be_sdk_test::HostCall;

use super::*;

/// A copy of a folder takes a while and is made whether or not the picker is there: closed meanwhile,
/// it goes out of sight and answers once the block is.
#[test]
fn a_copy_goes_on_once_the_picker_closes_and_answers_the_pick() {
    let (mut beside, _) = editor();
    let template = keep_a_template(&mut beside);
    let copying = || {
        let mut fixture = picking(&beside, filter(), BlockParent::Unfiled);
        fixture.settle();
        fixture.test.take_requests();
        more_kinds(&mut fixture);
        fixture.test.click(format!("picker.kind.{template}"));
        fixture.settle();
        let asked = fixture.test.take_requests().into_iter();
        let mut asked = asked.filter_map(|call| match call {
            HostCall::CopyBlocks { reply, .. } => Some(reply),
            _ => None,
        });
        let reply = asked.next().expect("the host is asked for a copy");
        assert!(
            fixture.says("Weekly plan"),
            "what comes at once says nothing"
        );
        fixture.test.advance(LOADING_GRACE);
        fixture.settle();
        assert!(fixture.says("Making\u{2026}") && !fixture.says("Weekly plan"));
        (fixture, reply)
    };

    let (mut fixture, reply) = copying();
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();
    assert!(!fixture.test.shown("picker.search"), "the list is closed");
    assert!(
        fixture.test.take_picked().is_empty(),
        "and answers nothing until the block is there"
    );
    let block_id = Uuid::new_v4();
    let copied = ImportedBlock {
        block_id,
        block_type: SHOWN_TYPE,
        name: None,
    };
    fixture.test.answer(reply, Ok(Some(copied)));
    fixture.settle();
    let picked = fixture.test.take_picked();
    assert!(
        matches!(picked.as_slice(), [Ok(Some(picked))] if picked.block_id == block_id),
        "answered {picked:?}"
    );

    // What placed it asks it the same way when its page goes out of sight or asks for another.
    let (mut fixture, reply) = copying();
    fixture.test.dismiss();
    fixture.settle();
    assert!(!fixture.test.shown("picker.search"));
    assert!(fixture.test.take_picked().is_empty());
    fixture.test.answer(reply, Ok(None));
    fixture.settle();
    assert_eq!(
        fixture.test.take_picked(),
        [Ok(None)],
        "nothing copied, nothing is picked"
    );
}
