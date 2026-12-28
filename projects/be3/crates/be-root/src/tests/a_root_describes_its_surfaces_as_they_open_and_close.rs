use std::collections::HashMap;
use std::time::Instant;

use be_lib_ui_types::{Key, Modifiers};
use be_sdk_api::accesskit::{Node, NodeId, TreeUpdate};

use super::*;

/// Draws a frame of the root for `time`, and keeps what it changed of the root's tree in `tree`,
/// as its host's graft does. Says whether it sent anything of it.
fn describe(root: &mut Root, time: u64, tree: &mut HashMap<NodeId, Node>) -> bool {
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
                held: None,
                presents_late: false,
                clock_stopped: false,
                stepped_while_recent: true,
                host_popups: Vec::new(),
                displays: Vec::new(),
            },
            Instant::now() + PATIENT,
        )
        .expect("the root draws");
    let Some(described) = done.main().accessibility else {
        return false;
    };
    let described: be_sdk_api::accessibility::Description =
        be_wasm_ops::decode(&described).expect("the tree is a description");
    for (id, mut node) in TreeUpdate::from(described.tree).nodes {
        // What it leaves out of a node it sent before, as its host's graft puts it back.
        if let Some(kept) = described.kept.iter().find(|kept| kept.node == id.0) {
            assert!(kept.restore(&tree[&id], &mut node), "what it kept fits");
        }
        tree.insert(id, node);
    }
    true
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

/// Hands the root `events`, and takes what the frames after them describe into `tree`.
fn after(
    root: &mut Root,
    time: &mut u64,
    events: Vec<be_lib_ui_types::input::Timed>,
    tree: &mut HashMap<NodeId, Node>,
) {
    root.input(None, 1.0, be_lib_ui_types::input::encode(&events))
        .expect("the root takes input");
    for _ in 0..4 {
        *time += 1;
        describe(root, *time, tree);
    }
}

#[test]
fn a_root_describes_its_surfaces_as_they_open_and_close() {
    let mut root = embedding();
    let mut time = 1;
    let mut tree = HashMap::new();
    describe(&mut root, time, &mut tree);
    assert!(!tree.is_empty(), "its first frame describes it");

    let shift = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    after(&mut root, &mut time, chord(Key::P, shift), &mut tree);
    assert!(names(&tree, "Command palette"), "the palette opened");

    let escape = chord(Key::Escape, Modifiers::NONE);
    after(&mut root, &mut time, escape, &mut tree);
    assert!(!names(&tree, "Command palette"), "the palette closed");

    let sent = (1..=4).filter(|frame| describe(&mut root, time + frame, &mut tree));
    assert_eq!(
        sent.count(),
        0,
        "a frame that changes nothing sends no tree"
    );
}
