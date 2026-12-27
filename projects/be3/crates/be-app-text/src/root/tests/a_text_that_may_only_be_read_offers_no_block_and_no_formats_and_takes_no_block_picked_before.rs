use super::*;
use be_sdk_beui::PickedBlock;

#[test]
fn a_text_that_may_only_be_read_offers_no_block_and_no_formats_and_takes_no_block_picked_before() {
    let mut editor = editor("one");
    editor.run();
    editor.click("text.insert-block");
    assert!(editor.placed_picker().is_some());

    editor.host().set_editable(false);
    editor.run();
    editor.take_block_commands();
    let applied = editor.store().applied(None);
    editor.answer_picker(Ok(Some(PickedBlock {
        block_id: Uuid::from_u128(9).into_bytes(),
        block_type: Uuid::from_u128(10).into_bytes(),
        linked: true,
        name: Some("Notes".to_owned()),
        placed: false,
    })));
    editor.run();
    assert_eq!(text(&editor), "one");
    let commands = editor.take_block_commands();
    assert!(
        commands.is_empty(),
        "the block stays where it was: {commands:?}"
    );

    editor.click("text.insert-block");
    editor.click("text.format.bold");
    editor.run();
    assert!(editor.placed_picker().is_none());
    assert_eq!(editor.store().applied(None), applied);
    editor.snapshot("a_text_that_may_only_be_read_offers_no_block_and_no_formats");
}
