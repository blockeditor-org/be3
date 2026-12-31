use be_sdk_beui::beui::accesskit;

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

    // What a screen reader is told, whose person has the table and not the bar.
    let said = |editor: &BeuiTest<DeterministicGameRoot>| {
        let document = editor.document();
        let tree = document.accessibility_view().expect("a tree");
        let mut told = tree
            .nodes()
            .filter(|node| node.role() == accesskit::Role::Status);
        told.find_map(|node| node.label().map(str::to_owned))
    };
    assert_eq!(said(&editor), None);

    let from = editor.rect_of("game.tile.1.1").center();
    let to = editor.rect_of("game.tile.1.0").center();
    editor.drag(from, to);
    editor.settle();
    assert!(editor.shown("game.choice.cancel"), "it asks all the same");
    assert_eq!(editor.label("game.question"), "Promote to");
    assert_eq!(said(&editor).as_deref(), Some("Promote to"));

    editor.click("game.choice.cancel");
    editor.settle();
    assert!(!editor.shown("game.actions"), "and is hidden again after");
}
