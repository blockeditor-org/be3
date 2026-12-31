use super::*;

#[test]
fn a_block_that_is_no_picture_is_a_card_with_its_name() {
    let (mut editor, _) = linking(linked(Uuid::from_u128(7), "Canvas"));
    editor.run();
    let placed = shown_block(&editor).expect("the canvas is placed");
    assert_eq!(placed.mode, ChildMode::Preview);
    editor.report_child(placed.child, |status| {
        status.state.intrinsic = Some(Vec2::new(300.0, 160.0));
    });
    editor.run();
    editor.click("text.embed.0");
    editor.run();
    editor.snapshot("a_block_that_is_no_picture_is_a_card_with_its_name");
    editor.key(Key::Enter, Modifiers::NONE);
    let opens = editor.take_opens();
    assert_eq!(opens.len(), 1);
    assert_eq!(opens[0].block_id, LINKED);
}
