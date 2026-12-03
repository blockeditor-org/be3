use super::*;

/// An app with the session's own editor (`be_block::DESKTOP_EDITOR`), which may be the shell.
fn desktop() -> AppManifest {
    let mut desktop = app(&["be3:desktop"]);
    desktop.editors.push(be_sdk_manifest::EditorManifest {
        id: be_block::DESKTOP_EDITOR.into_bytes(),
        name: "desktop".to_owned(),
        edits: be_sdk_manifest::Edits::Any,
        display_name: "Desktop".to_owned(),
        icon: String::new(),
        templates: Vec::new(),
        interaction: Default::default(),
        capabilities: Default::default(),
        resize: Default::default(),
        views: Vec::new(),
        accepts: Vec::new(),
        opens: Vec::new(),
        exporters: Vec::new(),
    });
    desktop
}

/// Only the instance the root names its session's editor's (`set_shell`) opens the shell's
/// watches, and only if its app may be the shell: another app named is refused them. Once
/// another is named, what it held of them ends.
#[test]
fn only_the_named_shell_s_instance_hears_and_makes_the_shell_s_watches_and_calls() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let screen = be_sdk_app_host::published::watching(be_sdk_api::ScreenInputWatch::OPEN).unwrap();
    let (shell, other) = (fresh_instance(), fresh_instance());
    let mut ends = Ends::granted_as("be3:desktop", &desktop(), shell);
    let mut others = Ends::granted_as("be3:desktop", &app(&["be3:desktop"]), other);

    set_shell(Some(other));
    let (refused, _) = others.start(None, screen.open, Vec::new());
    assert!(
        matches!(others.completed().as_slice(), [(op, Outcome::Err(OpError::Denied))] if *op == refused),
        "an app that may not be the shell is refused them, named or not"
    );

    set_shell(Some(shell));
    let (watch, _) = ends.start(None, screen.open, Vec::new());
    assert!(ends.completed().is_empty(), "the shell's instance opens them");
    assert!(be_host_base::watches::watched::<be_sdk_api::ScreenInputWatch>());

    set_shell(None);
    assert!(
        matches!(ends.completed().as_slice(), [(op, Outcome::Err(OpError::Denied))] if *op == watch),
        "no longer the shell's, what it held ends"
    );
    assert!(!be_host_base::watches::watched::<be_sdk_api::ScreenInputWatch>());
}
