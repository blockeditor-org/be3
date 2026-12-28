use be_wasm_root_api::HostCommand;

use super::*;

/// A frame each tenth of a second for two seconds: how often the root had its host raise the window.
fn raises(root: &mut Root, time: &mut u64) -> usize {
    let mut commands = Vec::new();
    for _ in 0..20 {
        *time += 100_000_000;
        step(root, *time);
        commands.extend(taken(root));
    }
    let raise = |command: &HostCommand| matches!(command, HostCommand::Raise);
    assert!(commands.iter().all(raise), "{commands:?}");
    commands.len()
}

/// Its window may be minimised as it is asked to close, so once the root waits for long, here for a
/// stack that never says what is saved, the window comes up: once, and again as it is asked again
/// with the question open.
#[test]
fn a_root_asked_to_close_has_its_window_raised_once_it_waits_for_long() {
    let mut root =
        embedding_beside(|path: &str| shipped_with_stack(path, || Ok(SILENT_APP.to_vec())));
    let mut time = 1;
    let deadline = Instant::now() + PATIENT;
    while !root.hears_close() {
        time += 1;
        step(&mut root, time);
        assert!(Instant::now() < deadline, "the root never waits for a close");
    }
    assert_eq!(raises(&mut root, &mut time), 0, "nobody asked it to close");
    root.ask_close();
    assert_eq!(raises(&mut root, &mut time), 1);
    root.ask_close();
    assert_eq!(raises(&mut root, &mut time), 1, "asked again");
}
