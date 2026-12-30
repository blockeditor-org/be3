use super::*;

use be_sdk_beui::OpenRequest;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_deterministic_game::DeterministicGameContent;

#[test]
fn a_module_that_loads_offers_a_new_game_of_it() {
    let (mut test, editor) = editor(filled(include_bytes!(env!("CHESS_WASM"))));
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

/// `module` made 1 MiB long by a custom section of nothing, since its page says how long it is and
/// the painting is not to change with how the game compiles.
fn filled(module: &[u8]) -> Vec<u8> {
    const LENGTH: usize = 1 << 20;
    // The section's id, then its length in five bytes.
    let section = LENGTH - module.len() - 6;
    let mut length = [0, 7, 14, 21, 28].map(|shift| (section >> shift) as u8 & 0x7f | 0x80);
    length[4] &= 0x7f;
    let mut filled = module.to_vec();
    filled.push(0);
    filled.extend(length);
    filled.resize(LENGTH, 0);
    filled
}
