use be_wasm_root_api::LockState;
use be_wasm_stack_api::SessionSettings;

use super::*;

/// With no display to show it the root is given a frame a second, and still locks as the session
/// was idle for the set time: its next frame asks for the lock, and the one after draws the lock
/// screen, which the display plugged in next shows.
#[test]
fn a_root_on_no_display_locks_in_two_frames_once_idle() {
    let mut root = embedding();
    let lock = |locked| LockState {
        generation: 0,
        available: true,
        locked,
        checking: false,
        refused: None,
        user: "Ada Lovelace".to_owned(),
        power: Vec::new(),
        retry_at: None,
    };
    root.show_lock(lock(false));
    let mut time = 1;
    hand(&mut root, &mut time, Vec::new());
    let after = SessionSettings::default()
        .lock_after
        .map(Duration::from_secs)
        .expect("never, only when chosen");
    let used = Instant::now();
    let second = 1_000_000_000;

    root.show_idle(used + after - Duration::from_secs(1), used);
    step(&mut root, second);
    assert!(!root.take_lock_asked(), "a second early");
    root.show_idle(used + after, used);
    step(&mut root, 2 * second);
    assert!(root.take_lock_asked());
    root.show_lock(lock(true));
    assert!(step(&mut root, 3 * second).locked);
}
