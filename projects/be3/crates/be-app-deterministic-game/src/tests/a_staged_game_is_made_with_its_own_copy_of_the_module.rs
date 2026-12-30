use super::*;

use be_sdk_beui::BlockParent;
use be_sdk_test::HostCall;

#[test]
fn a_staged_game_is_made_with_its_own_copy_of_the_module() {
    let mut editor = BeuiTest::<DeterministicGameRoot>::creation("tic_tac_toe");
    editor.commit_creation();

    let asked = editor.take_requests();
    let [HostCall::ReadData { reply, path }]: [_; 1] =
        asked.try_into().unwrap_or_else(|asked: Vec<_>| {
            panic!("it asked for {asked:?} rather than the staged game")
        })
    else {
        panic!("it asked for something other than the staged game");
    };
    assert_eq!(path, "games/tic_tac_toe.wasm");
    editor.answer(reply, Ok(TIC_TAC_TOE.to_vec()));
    editor.run();
    let game = editor.created().unwrap();

    let store = editor.store();
    let module = store
        .content::<DeterministicGameContent>(Some(game))
        .root()
        .module
        .map(Uuid::from)
        .expect("the game plays a module");
    assert_ne!(module, game);
    assert_eq!(
        store.block(module).unwrap().parent,
        Some(BlockParent::Block(game))
    );
    let copied = store.content::<GameModuleContent>(Some(module));
    assert_eq!(copied.data(), TIC_TAC_TOE);
    assert_eq!(copied.header().source_name, "tic_tac_toe.wasm");
}
