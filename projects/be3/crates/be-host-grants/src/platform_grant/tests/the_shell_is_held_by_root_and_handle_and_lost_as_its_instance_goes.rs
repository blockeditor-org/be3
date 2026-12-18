use super::*;

/// Whether `ends` may open the shell's own watch now: opened, answered nothing yet.
fn opens_the_shell_s(ends: &mut Ends) -> bool {
    let screen = be_sdk_app_host::published::watching(be_sdk_api::ScreenInputWatch::OPEN).unwrap();
    ends.start(None, screen.open, Vec::new());
    ends.completed().is_empty()
}

/// A root's handles start afresh, so the shell is held by the root that spawned an instance and
/// its handle there: a restarted root's instance with an old handle is not the old shell, and
/// granting it the shell leaves the old one's. Once an instance's interfaces go, it holds the
/// shell no longer (`shell_held`).
#[test]
fn the_shell_is_held_by_root_and_handle_and_lost_as_its_instance_goes() {
    if !cfg!(target_os = "linux") {
        return;
    }
    naming_the_shell();
    let (first, second) = (fresh_root(), fresh_root());
    assert!(!shell_held());
    let mut old = Ends::granted_as("be3:desktop", &desktop(), first, 1);
    grant_shell(&desktop(), first, 1, true);
    assert!(opens_the_shell_s(&mut old), "the first root's shell");
    assert!(shell_held());

    // The root restarts: its instance reuses the handle, for an app that may not be the shell.
    let mut reused = Ends::granted_as("be3:desktop", &app(&["be3:desktop"]), second, 1);
    assert!(
        !opens_the_shell_s(&mut reused),
        "not the old shell's, though the old one runs"
    );
    grant_shell(&app(&["be3:desktop"]), second, 1, true);
    assert!(
        !opens_the_shell_s(&mut reused),
        "an app that may not be the shell never is"
    );
    assert!(
        opens_the_shell_s(&mut old),
        "the old root's shell is its own until it is taken back"
    );

    // The new root's shell is granted it, and the old one's taken back: what it held ends.
    let mut shell = Ends::granted_as("be3:desktop", &desktop(), second, 2);
    grant_shell(&desktop(), second, 2, true);
    grant_shell(&desktop(), first, 1, false);
    assert!(opens_the_shell_s(&mut shell));
    let completed = old.completed();
    assert!(
        matches!(
            completed.as_slice(),
            [
                (_, Outcome::Err(OpError::Denied)),
                (_, Outcome::Err(OpError::Denied))
            ]
        ),
        "taken back, the old shell's watches end: {completed:?}"
    );
    assert!(!opens_the_shell_s(&mut old));

    drop(shell);
    assert!(!shell_held(), "its instance gone, nothing holds the shell");
}
