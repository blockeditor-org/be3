use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

/// A module stored in a form this build cannot read, and one with nothing in it, say so: neither
/// becomes a game by being waited for.
#[test]
fn a_module_that_does_not_read_or_holds_nothing_says_so_rather_than_loading() {
    let (test, _editor) = editor(Vec::new());
    assert!(test.shown("game-module.error"));

    let owner = open(&Host::default(), Uuid::new_v4());
    let mut test = BeuiTest::<GameModuleRoot>::new(owner);
    test.store().hold_unreadable::<GameModuleContent>(None);
    test.run();
    assert!(test.shown("editor.failed"));
}
