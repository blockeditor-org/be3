use super::*;

#[test]
fn a_reply_leaves_the_keyboard_on_the_move_it_joins() {
    let mut actions = played(TIC_TAC_TOE, &[(ACCOUNT, "b2")]);
    let mut editor = editor_after(TIC_TAC_TOE.to_vec(), actions.clone());
    editor.click("game.history.0.0");
    let chosen = editor.document().input().focused();
    assert_eq!(chosen, editor.document().find_test_id("game.history.0.0"));

    taken(TIC_TAC_TOE, &mut actions, OPPONENT, "a3");
    let reply = actions.pop().expect("the reply");
    editor.edit::<DeterministicGameContent>(
        None,
        &DeterministicGame::play(reply.actor, reply.action),
    );
    editor.run();
    assert_eq!(editor.label("game.history.0.1"), "a3");
    assert_eq!(editor.document().input().focused(), chosen);
}
