use super::*;

/// Only an instance its root grants the shell (`extension-grant.shell`) opens the shell's
/// watches, and only if its app may be the shell: another app granted it is refused them. Once
/// the shell is taken back, what it held of them ends.
#[test]
fn only_the_named_shell_s_instance_hears_and_makes_the_shell_s_watches_and_calls() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let screen = be_sdk_app_host::published::watching(be_sdk_api::ScreenInputWatch::OPEN).unwrap();
    naming_the_shell();
    let root = fresh_root();
    let (shell, other) = (1, 2);
    let mut ends = Ends::granted_as("be3:desktop", &desktop(), root, shell);
    let mut others = Ends::granted_as("be3:desktop", &app(&["be3:desktop"]), root, other);

    grant_shell(&app(&["be3:desktop"]), root, other, true);
    let (refused, _) = others.start(None, screen.open, Vec::new());
    assert!(
        matches!(others.completed().as_slice(), [(op, Outcome::Err(OpError::Denied))] if *op == refused),
        "an app that may not be the shell is refused them, granted it or not"
    );

    grant_shell(&desktop(), root, shell, true);
    let (watch, _) = ends.start(None, screen.open, Vec::new());
    assert!(
        ends.completed().is_empty(),
        "the shell's instance opens them"
    );
    assert!(be_host_base::watches::watched::<be_sdk_api::ScreenInputWatch>());

    grant_shell(&desktop(), root, shell, false);
    assert!(
        matches!(ends.completed().as_slice(), [(op, Outcome::Err(OpError::Denied))] if *op == watch),
        "no longer the shell's, what it held ends"
    );
    assert!(!be_host_base::watches::watched::<
        be_sdk_api::ScreenInputWatch,
    >());
}
