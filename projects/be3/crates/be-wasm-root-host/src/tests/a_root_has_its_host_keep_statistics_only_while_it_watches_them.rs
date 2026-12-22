use be_lib_ui_types::Modifiers;
use be_wasm_root_testing::WATCHES_STATISTICS;

use super::*;

#[test]
fn a_root_has_its_host_keep_statistics_only_while_it_watches_them() {
    let mut root = root();
    step(&mut root, 1);
    assert!(!root.watching_statistics(), "the root asked for none yet");
    for (time, watches) in [(2, true), (4, false)] {
        press_key(&mut root, WATCHES_STATISTICS, Modifiers::NONE);
        step(&mut root, time);
        step(&mut root, time + 1);
        assert_eq!(root.watching_statistics(), watches);
    }
}
