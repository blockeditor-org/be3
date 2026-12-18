use crate::ONBOARDING_SURFACE;
use be_lib_geometry::pos2;
use be_wasm_root_api::{CoreFailure, HostCommand, HostView};

use super::*;

fn asks(
    root: &mut Root,
    time: &mut u64,
    events: Vec<be_lib_ui_types::input::Timed>,
) -> Vec<HostCommand> {
    if !events.is_empty() {
        root.input(None, 1.0, be_lib_ui_types::input::encode(&events))
            .expect("the root takes input");
    }
    for _ in 0..4 {
        *time += 1;
        step(root, *time);
    }
    taken(root)
}

fn painting(root: &mut Root, time: &mut u64, surface: u32) -> beui_paint_format::Painting {
    let _ = asks(root, time, Vec::new());
    own_paintings(root, *time)
        .into_iter()
        .find(|(id, _)| *id == u64::from(surface))
        .map(|(_, painting)| painting)
        .expect("the root paints the surface")
}

fn failed() -> HostView {
    HostView {
        failure: Some(CoreFailure {
            message: "This device's copy of the blocks cannot be read.".to_owned(),
        }),
        ..HostView::default()
    }
}

/// After the host failed, the root shows why: Restart, Copy its message, Exit, or deleting the
/// client database, asked first. The block stack's own waits (a recovery phrase, unlocking,
/// pairing) are tested against the real stack in be-host-tests.
#[test]
fn a_root_shows_its_hosts_failure_and_asks_before_deleting_its_local_copy() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);

    // After a failure: Restart, Copy its message, Exit, or deleting the client database,
    // asked first.
    show_core(&mut root, failed());
    beui_paint_snapshot::assert_painting(
        "a_root_shows_its_hosts_failure",
        painting(&mut root, &mut time, ONBOARDING_SURFACE),
    );
    let commands = asks(&mut root, &mut time, click(pos2(225.0, 327.0)));
    assert!(
        matches!(commands.as_slice(), [HostCommand::Restart]),
        "{commands:?}"
    );
    let commands = asks(&mut root, &mut time, click(pos2(306.0, 327.0)));
    assert!(commands.is_empty(), "{commands:?}");
    assert_eq!(root.take_copies().len(), 1, "Copy copies the message");
    let commands = asks(&mut root, &mut time, click(pos2(576.0, 327.0)));
    assert!(
        matches!(commands.as_slice(), [HostCommand::Exit]),
        "{commands:?}"
    );
    let commands = asks(&mut root, &mut time, click(pos2(443.0, 327.0)));
    assert!(commands.is_empty(), "asking deletes nothing: {commands:?}");
    beui_paint_snapshot::assert_painting(
        "a_root_asks_before_deleting_its_hosts_local_copy",
        painting(&mut root, &mut time, ONBOARDING_SURFACE),
    );
}
