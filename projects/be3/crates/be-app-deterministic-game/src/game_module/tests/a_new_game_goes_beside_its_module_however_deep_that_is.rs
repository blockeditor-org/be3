use be_sdk_beui::be_block::WORKSPACE_TYPE;
use be_sdk_beui::{
    AccessLevel, BlockCommand, BlockInfo, BlockParent, BlockQuery, BlockTypeDescriptor, Catalog,
    OpenRequest, Press,
};

use super::*;

/// A game goes in the innermost folder over its module that this account may change, which is
/// waited for where the button is pressed before that is known.
#[test]
fn a_new_game_goes_beside_its_module_however_deep_that_is() {
    let host = Host::default();
    let (mut test, editor) = editor_of(&host, include_bytes!(env!("CHESS_WASM")).to_vec());
    test.catalog(Catalog {
        types: vec![BlockTypeDescriptor {
            block_type: WORKSPACE_TYPE,
            display_name: "Workspace".to_owned(),
            color: None,
            icon_codepoint: String::new(),
            children: Default::default(),
            press: Press::Zoom,
            plain_file: false,
            frozen: true,
        }],
        ..Catalog::default()
    });
    let says = |test: &BeuiTest<GameModuleRoot>, words: &str| {
        let document = test.document();
        let root = document.root().expect("it is drawn");
        find_text(&document, root, words, Match::Contains).is_some()
    };
    let over = BlockQuery::Parents(editor.block_id());
    test.store().leave_listing(over);
    host.await_blocks(over);
    test.run();
    test.click("game-module.new-game");
    test.run();
    assert!(says(&test, "Finding the folder it goes in\u{2026}"));
    test.snapshot("a_new_game_waits_for_the_folder_it_goes_in");
    host.fail_blocks(over, "the files did not load".to_owned());
    test.run();
    assert!(
        test.shown("game-module.no-game") && !says(&test, "Finding"),
        "it says that none was made"
    );
    test.snapshot("a_new_game_whose_folder_did_not_load_is_not_made");

    host.await_blocks(over);
    test.click("game-module.new-game");
    test.run();
    assert!(!test.shown("game-module.no-game"));
    assert!(test.take_opens().is_empty(), "where it goes is not known");

    let [files, folder, viewed] = [0x0b50, 0x0b51, 0x0b52].map(Uuid::from_u128);
    let held = |id, parent, access| BlockInfo {
        access,
        ..BlockInfo::new(id, WORKSPACE_TYPE, parent)
    };
    let holders = vec![
        held(files, BlockParent::Root, AccessLevel::Manage),
        held(folder, BlockParent::Block(files), AccessLevel::Edit),
        held(viewed, BlockParent::Block(folder), AccessLevel::View),
    ];
    host.set_blocks(over, holders);
    test.run();
    let opened = test.take_opens();
    let [OpenRequest { block_id: game, .. }] = opened.as_slice() else {
        panic!("pressing it opens one game, opened {opened:?}");
    };
    let mut commands = test.take_block_commands().into_iter();
    let put = commands.find_map(|(block, command)| match command {
        BlockCommand::Place { parent, .. } if block == *game => Some(parent),
        _ => None,
    });
    assert_eq!(put, Some(BlockParent::Block(folder)));
}
