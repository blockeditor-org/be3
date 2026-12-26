use be_lib_ui_types::{ClipItem, Modifiers};
use be_wasm_root_testing::{SHARED_TEXT, SHARES};

use super::*;

/// What the root shares once its key for it is pressed.
fn shared(root: &mut Root, time: u64) -> Vec<Option<String>> {
    press_key(root, SHARES, Modifiers::NONE);
    step(root, time);
    step(root, time + 1);
    root.take_shares()
        .iter()
        .flatten()
        .map(|item| be_wasm_ops::decode::<ClipItem>(item).and_then(|item| item.as_text()))
        .collect()
}

#[test]
fn a_root_shares_through_its_hosts_share_sheet_where_it_has_one() {
    let mut root = root();
    step(&mut root, 1);
    assert_eq!(shared(&mut root, 2), [], "its host has no share sheet");
    root.set_share_sheet(true);
    assert_eq!(shared(&mut root, 4), [Some(SHARED_TEXT.to_owned())]);
}
