use super::*;

/// Whether `ends` may open the shell's own watch now: opened, answered nothing yet.
fn opens_the_shell_s(ends: &mut Ends) -> bool {
    let screen = be_sdk_app_host::published::watching(be_sdk_api::ScreenInputWatch::OPEN).unwrap();
    ends.start(None, screen.open, Vec::new());
    ends.completed().is_empty()
}

/// A root's handles start afresh, so the shell is named by the root that spawned an instance and
/// its handle there. A restarted root's instance with an old handle is not the old shell, even
/// while the old one has not gone yet; of two roots, only the one named holds it; and once the
/// root that named it is gone (`clear_shell`), no instance holds it.
#[test]
fn the_shell_is_named_by_root_and_handle_and_cleared_as_its_root_goes() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let _naming = naming_the_shell();
    let (first, second) = (fresh_root(), fresh_root());
    let mut old = Ends::granted_as("be3:desktop", &desktop(), first, 1);
    set_shell(first, Some(1));
    assert!(opens_the_shell_s(&mut old), "the first root's shell");

    // The root restarts: its instance reuses the handle, for an app that may not be the shell.
    let mut reused = Ends::granted_as("be3:desktop", &app(&["be3:desktop"]), second, 1);
    assert!(
        !opens_the_shell_s(&mut reused),
        "not the old shell's, though the old one runs"
    );
    set_shell(second, Some(1));
    assert!(
        !opens_the_shell_s(&mut reused),
        "an app that may not be the shell never is"
    );
    assert!(
        !opens_the_shell_s(&mut old),
        "the old root's shell is not one any more"
    );

    // Of two roots, the one named holds it.
    let mut shell = Ends::granted_as("be3:desktop", &desktop(), second, 2);
    set_shell(second, Some(2));
    assert!(opens_the_shell_s(&mut shell));
    assert!(!opens_the_shell_s(&mut old));

    clear_shell();
    let completed = shell.completed();
    assert!(
        matches!(completed.as_slice(), [(_, Outcome::Err(OpError::Denied))]),
        "its root gone, the shell's watch ends: {completed:?}"
    );
    assert!(!opens_the_shell_s(&mut shell));
}
