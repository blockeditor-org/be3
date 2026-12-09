use be_lib_ui_types::input::{ImeEvent, Input};
use be_lib_ui_types::{ClipItem, Key, Modifiers};

use super::*;

#[test]
fn a_roots_dialog_shares_through_its_hosts_share_sheet() {
    // A host with a share sheet (`host.share-sheet`) has the dialog offer Share, first in its
    // footer as a secondary action, which hands what its field holds to the host (`host.share`).
    let mut root = embedding();
    root.set_share_sheet(true);
    let mut time = 1;
    step(&mut root, time);
    open_dialog(&mut root, &mut time);
    let typed: Vec<_> = [
        ImeEvent::Enabled,
        ImeEvent::CommitText("March".to_owned()),
    ]
    .into_iter()
    .map(|event| Input::Ime(event).into())
    .collect();
    root.input(None, be_lib_ui_types::input::encode(&typed))
        .expect("the root takes input");

    // Tab walks from the field to Share, and Enter presses it.
    let mut keys = chord(Key::Tab, Modifiers::NONE);
    keys.extend(chord(Key::Enter, Modifiers::NONE));
    let shared = (0..12)
        .find_map(|step_at| {
            if step_at == 2 {
                root.input(None, be_lib_ui_types::input::encode(&keys))
                    .expect("the root takes input");
            }
            time += 1;
            step(&mut root, time);
            root.take_shares().pop()
        })
        .expect("Share in the dialog hands the host a clip to share");
    let text = shared
        .iter()
        .filter_map(|item| be_wasm_ops::decode::<ClipItem>(item))
        .find_map(|item| item.as_text())
        .expect("the share holds plain text");
    assert_eq!(text, "March", "it shares what the field holds");
    assert!(root.take_copies().is_empty(), "sharing copies nothing");
}
