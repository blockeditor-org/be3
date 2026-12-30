use super::*;

use be_sdk_beui::OpenRequest;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_deterministic_game::DeterministicGameContent;

#[test]
fn a_module_that_loads_offers_a_new_game_of_it() {
    let (mut test, editor) = editor(include_bytes!(env!("CHESS_WASM")).to_vec());
    test.snapshot("a_module_that_loads_offers_a_new_game_of_it");

    test.click("game-module.new-game");
    test.run();

    let opened = test.take_opens();
    let [OpenRequest { block_id: game, .. }] = opened.as_slice() else {
        panic!("pressing it opens the game, opened {opened:?}");
    };
    let made = test.content::<DeterministicGameContent>(Some(*game));
    assert_eq!(made.root().module.map(Uuid::from), Some(editor.block_id()));
    assert_eq!(opened[0].block_type, DeterministicGameContent::CONTENT_TYPE);
}
