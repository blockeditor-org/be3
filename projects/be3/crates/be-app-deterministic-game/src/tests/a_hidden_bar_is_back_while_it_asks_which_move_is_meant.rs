use super::*;

#[test]
fn a_hidden_bar_is_back_while_it_asks_which_move_is_meant() {
    let mut editor = editor_after(CHESS.to_vec(), before_a_promotion());
    editor.settle();
    editor.click("game.actions.grip");
    editor.settle();
    editor.click("grip.dock.bar.hide");
    editor.settle();
    assert!(!editor.shown("game.actions"), "the person hid it");

    let from = editor.rect_of("game.tile.1.1").center();
    let to = editor.rect_of("game.tile.1.0").center();
    editor.drag(from, to);
    editor.settle();
    assert!(editor.shown("game.choice.cancel"), "it asks all the same");
    assert_eq!(editor.label("game.question"), "Promote to");

    editor.click("game.choice.cancel");
    editor.settle();
    assert!(!editor.shown("game.actions"), "and is hidden again after");
}
