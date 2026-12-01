use super::*;

#[test]
fn root_runs_a_staged_app_alone() {
    assert_eq!(
        parse(&words(""), None, LINUX).map(|parsed| parsed.root),
        Ok(Some("be3.root".to_owned())),
        "be-host runs be-root unless told otherwise"
    );
    assert_eq!(
        parse(&words("--root=be3.root-testing"), None, LINUX),
        Ok(Arguments {
            root: Some("be3.root-testing".to_owned()),
            ..Arguments::default()
        }),
        "--root=APP names the staged app whose entry point runs as the root"
    );
    assert!(
        parse(&words("--root="), None, LINUX).is_err(),
        "--root= names no app"
    );
    assert!(
        parse(&words("--root"), None, LINUX).is_err(),
        "the root is the default, so --root alone is no way of asking for it"
    );
    assert_eq!(
        parse(&words("--own-ui --dev-workspace"), None, LINUX),
        Ok(Arguments {
            root: None,
            dev_workspace: true,
            ..Arguments::default()
        }),
        "--own-ui runs be-host's own UI until it goes"
    );
    assert!(
        parse(&words("--own-ui --root=be3.root-testing"), None, LINUX).is_err(),
        "--own-ui runs no root, so it names none"
    );
    assert_eq!(
        parse(&words("--desktop"), Some(DRM), true),
        Ok(Arguments {
            desktop: true,
            drm: true,
            ..Arguments::default()
        }),
        "a root runs as a login session, its lock screen showing the host's screen lock"
    );
}
