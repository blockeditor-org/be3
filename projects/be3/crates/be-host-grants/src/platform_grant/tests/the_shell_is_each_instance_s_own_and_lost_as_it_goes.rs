use super::*;

/// Whether `ends` may open the shell's own watch now: opened, answered nothing yet.
fn opens_the_shell_s(ends: &mut Ends) -> bool {
    let screen = be_sdk_app_host::published::watching(be_sdk_api::ScreenInputWatch::OPEN).unwrap();
    ends.start(None, screen.open, Vec::new());
    ends.completed().is_empty()
}

/// Each instance holds the shell or not on its own: granting it to one leaves another's. Once an
/// instance's interfaces go, it holds the shell no longer (`shell_held`).
#[test]
fn the_shell_is_each_instance_s_own_and_lost_as_it_goes() {
    if !cfg!(target_os = "linux") {
        return;
    }
    naming_the_shell();
    let (first, second) = (fresh_instance(), fresh_instance());
    assert!(!shell_held());
    let mut old = Ends::granted_as("be3:desktop", first);
    grant_shell(first, true);
    assert!(opens_the_shell_s(&mut old), "the first's");
    assert!(shell_held());

    // The second is granted it, and the first's taken back: what it held ends.
    let mut shell = Ends::granted_as("be3:desktop", second);
    assert!(
        !opens_the_shell_s(&mut shell),
        "not the shell, though the first is"
    );
    grant_shell(second, true);
    assert!(
        opens_the_shell_s(&mut old),
        "the first's until it is taken back"
    );
    grant_shell(first, false);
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
