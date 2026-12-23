use std::collections::HashMap;
use std::time::Instant;

use be_lib_ui_types::{Key, Modifiers};
use be_sdk_api::accesskit::{Node, NodeId, TreeUpdate};

use super::*;

/// Draws a frame of the root for `time` with its host asking for its tree, and keeps what the
/// frame changed of it in `tree`, as its host's graft does.
fn describe(root: &mut Root, time: u64, tree: &mut HashMap<NodeId, Node>) {
    let done = root
        .frame(
            FrameRequest {
                time,
                wall_clock: 0,
                utc_offset: 0,
                preferences: Default::default(),
                windows: vec![be_wasm_root_api::ShownWindow {
                    window: None,
                    size: window(),
                    safe_area: Default::default(),
                }],
                reports: Vec::new(),
                describe: true,
                held: None,
                presents_late: false,
                clock_stopped: false,
                host_popups: Vec::new(),
                displays: Vec::new(),
            },
            Instant::now() + PATIENT,
        )
        .expect("the root draws");
    let described: be_sdk_api::accessibility::Description = be_wasm_ops::decode(
        &done
            .main()
            .accessibility
            .expect("the root answers its tree while asked for it"),
    )
    .expect("the tree is a description");
    let Some(update) = described.tree.map(TreeUpdate::from) else {
        return;
    };
    for (id, mut node) in update.nodes {
        // What it leaves out of a node it sent before, as its host's graft puts it back.
        if let Some(kept) = described.kept.iter().find(|kept| kept.node == id.0) {
            assert!(kept.restore(&tree[&id], &mut node), "what it kept fits");
        }
        tree.insert(id, node);
    }
}

/// Whether the tree has a node labelled `label`, reached from its window node.
fn names(tree: &HashMap<NodeId, Node>, label: &str) -> bool {
    let mut pending = vec![NodeId(0)];
    while let Some(id) = pending.pop() {
        let Some(node) = tree.get(&id) else {
            continue;
        };
        if node.label() == Some(label) {
            return true;
        }
        pending.extend(node.children().iter().copied());
    }
    false
}

#[test]
fn a_root_describes_its_surfaces_once_asked_and_those_it_opens_after() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);

    // Its palette opens while its host asks for no tree: the root answers none.
    let chord = chord(
        Key::P,
        Modifiers {
            shift: true,
            ..Modifiers::CTRL
        },
    );
    hand(&mut root, &mut time, chord);
    time += 1;
    assert!(
        step(&mut root, time).main().accessibility.is_none(),
        "no tree while its host asks for none"
    );

    // Asked for it then, the root answers its whole tree within a few frames: the palette open
    // since before is in it, by name.
    let mut tree = HashMap::new();
    for _ in 0..4 {
        time += 1;
        describe(&mut root, time, &mut tree);
    }
    assert!(
        names(&tree, "Command palette"),
        "the palette opened before the host asked is in the tree"
    );

    // A dialog opened after that is in it too, from what each frame changed.
    hand(&mut root, &mut time, chord_escape());
    let _ = menu(&mut root, &mut time, Entry::Contacts);
    for _ in 0..4 {
        time += 1;
        describe(&mut root, time, &mut tree);
    }
    assert!(
        names(&tree, "Contacts"),
        "the dialog opened after the host asked is in the tree"
    );
}

fn chord_escape() -> Vec<be_lib_ui_types::input::Timed> {
    chord(Key::Escape, Modifiers::NONE)
}
