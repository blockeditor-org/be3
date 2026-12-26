use be_lib_ui_types::Modifiers;
use be_wasm_root_api::LockState;
use be_wasm_root_testing::{STRAY_PASSWORD, UNLOCKS_TWICE};

use super::*;

fn lock(locked: bool, retry_at: Option<u64>) -> LockState {
    LockState {
        generation: 0,
        available: true,
        locked,
        checking: false,
        refused: None,
        user: "Ada Lovelace".to_owned(),
        power: Vec::new(),
        retry_at,
    }
}

/// The passwords that reach the host once the root hands it two at once.
fn handed(root: &mut Root, time: &mut u64) -> Vec<String> {
    press_key(root, UNLOCKS_TWICE, Modifiers::NONE);
    (0..4)
        .filter_map(|_| {
            *time += 1;
            step(root, *time);
            root.take_unlock()
                .map(|password| password.as_str().expect("typed as text").to_owned())
        })
        .collect()
}

#[test]
fn a_password_reaches_the_host_only_while_locked_with_none_checked_or_waited_for() {
    let mut root = root();
    let mut time = 1;
    step(&mut root, time);
    let nothing: [&str; 0] = [];
    assert_eq!(
        handed(&mut root, &mut time),
        nothing,
        "while the session is not locked, a password is dropped unchecked"
    );

    root.show_lock(lock(true, None));
    assert_eq!(
        handed(&mut root, &mut time),
        [STRAY_PASSWORD],
        "locked, the host is handed one, and another while it checks that one is dropped"
    );
    assert_eq!(
        handed(&mut root, &mut time),
        nothing,
        "while the host checks one, another is dropped"
    );

    // The host refuses it and makes the person wait.
    root.show_lock(lock(true, Some(time + 5_000_000_000)));
    assert_eq!(
        handed(&mut root, &mut time),
        nothing,
        "while the host makes the person wait, a password is dropped"
    );
    root.show_lock(lock(true, None));
    assert_eq!(
        handed(&mut root, &mut time),
        [STRAY_PASSWORD],
        "the wait over, the host is handed one again"
    );
}
