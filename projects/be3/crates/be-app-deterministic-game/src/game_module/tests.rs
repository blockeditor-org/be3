use be_sdk_beui::Editor;
use be_sdk_beui::FrameChrome;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_deterministic_game::{GameModuleContent, GameModuleFile};
use uuid::Uuid;

use crate::game_module::root::GameModuleRoot;

mod a_module_that_does_not_read_or_holds_nothing_says_so_rather_than_loading;
mod a_module_that_loads_offers_a_new_game_of_it;
mod a_module_that_will_not_load_says_why;
mod a_new_game_goes_beside_its_module_however_deep_that_is;
mod a_new_one_is_made_of_the_files_its_type_reads;
mod on_a_phone_the_replace_panel_is_gathered_beside_the_module;
mod the_replace_panel_goes_away_with_the_chrome;

const ACCOUNT: Uuid = Uuid::from_u128(0x6761_6d65_2d74_6573_742d_6163_636f_756e);

fn editor(module: Vec<u8>) -> (BeuiTest<GameModuleRoot>, Editor) {
    editor_of(&Host::default(), module)
}

fn editor_of(host: &Host, module: Vec<u8>) -> (BeuiTest<GameModuleRoot>, Editor) {
    let block = Uuid::new_v4();
    host.set_editable(true);
    host.set_client_id(ACCOUNT);
    let owner = open(host, block);
    let editor = *owner;
    let mut test = BeuiTest::new(owner);
    test.hold(None, GameModuleFile::from_file("game.wasm", module));
    test.run();
    (test, editor)
}
