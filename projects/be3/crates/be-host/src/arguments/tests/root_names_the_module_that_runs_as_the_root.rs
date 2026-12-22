use super::*;

#[test]
fn root_names_the_module_that_runs_as_the_root() {
    assert_eq!(
        parse(&words(""), None, LINUX).map(|parsed| parsed.root),
        Ok("be_root.wasm".to_owned()),
        "be-host runs be-root unless told otherwise"
    );
    assert_eq!(
        parse(&words("--root=root_testing.wasm"), None, LINUX),
        Ok(Arguments {
            root: "root_testing.wasm".to_owned(),
            ..Arguments::default()
        }),
        "--root=MODULE names the module that runs as the root"
    );
    assert!(
        parse(&words("--root="), None, LINUX).is_err(),
        "--root= names no module"
    );
    assert!(
        parse(&words("--root"), None, LINUX).is_err(),
        "the root is the default, so --root alone is no way of asking for it"
    );
    assert!(
        parse(&words("--own-ui"), None, LINUX).is_err(),
        "be-host has no UI of its own to run in place of a root"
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
