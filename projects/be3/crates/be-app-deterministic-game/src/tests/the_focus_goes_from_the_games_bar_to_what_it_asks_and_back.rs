use super::*;

#[test]
fn the_focus_goes_from_the_games_bar_to_what_it_asks_and_back() {
    let mut editor = editor_after(CHESS.to_vec(), before_a_promotion());
    editor.settle();
    let holds = |editor: &BeuiTest<DeterministicGameRoot>, part: &str| {
        let document = editor.document();
        let part = document.find_test_id(part).expect("it is shown");
        let place = document.node_rect(part).expect("it has a place");
        let focused = document
            .input()
            .focused()
            .and_then(|focused| document.node_rect(focused));
        focused.is_some_and(|focused| place.expand(1.0).contains_rect(focused))
    };
    for key in [Key::Tab, Key::ArrowRight] {
        editor.key(key, Modifiers::NONE);
    }
    assert!(holds(&editor, "game.player"));

    let (from, to) = (
        editor.rect_of("game.tile.1.1"),
        editor.rect_of("game.tile.1.0"),
    );
    // A finger's drag leaves the focus where it is, unlike a mouse's press.
    editor.swipe(from.center(), to.center());
    editor.settle();
    let queen = offered(CHESS, &before_a_promotion(), ACCOUNT)
        .iter()
        .position(|option| option.choice.is_some())
        .expect("the pawn becomes something");
    assert!(holds(&editor, &format!("game.choice.{queen}")));

    editor.click("game.choice.cancel");
    editor.settle();
    assert!(holds(&editor, "game.player"));
}
