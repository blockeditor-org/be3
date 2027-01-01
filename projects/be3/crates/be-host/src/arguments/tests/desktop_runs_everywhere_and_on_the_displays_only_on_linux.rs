use super::*;

#[test]
fn desktop_runs_everywhere_and_on_the_displays_only_on_linux() {
    for linux in [true, false] {
        assert_eq!(
            parse(
                &words("--dev-workspace --desktop be3:link --bogus=1"),
                None,
                linux
            ),
            Ok(Arguments {
                desktop: true,
                opened: vec![OpenedWith::Link("be3:link".to_owned())],
                unknown: words("--dev-workspace --bogus=1"),
                ..Arguments::default()
            }),
            "--desktop runs the desktop shell in a window, a link opens it, and the rest is the root's (linux: {linux})"
        );
    }

    assert_eq!(
        parse(&words("--desktop"), Some("drm"), true),
        Ok(Arguments {
            desktop: true,
            drm: true,
            ..Arguments::default()
        }),
        "a login session is the desktop shell on the displays themselves"
    );
    assert_eq!(
        parse(&words("--desktop"), Some("winit"), true),
        Ok(Arguments {
            desktop: true,
            ..Arguments::default()
        }),
        "beui checks every other platform name"
    );
    assert_eq!(
        parse(&words(""), Some("drm"), true),
        Ok(Arguments {
            drm: true,
            ..Arguments::default()
        }),
        "the workspace shell may run on the displays too"
    );
    assert_eq!(
        parse(&words("--install-login-session /opt"), None, true),
        Ok(Arguments {
            login_session: Some(LoginSessionSetup::Install(Some("/opt".to_owned()))),
            ..Arguments::default()
        })
    );
    assert_eq!(
        parse(&words("--uninstall-login-session"), None, true),
        Ok(Arguments {
            login_session: Some(LoginSessionSetup::Uninstall(None)),
            ..Arguments::default()
        })
    );

    for refused in [
        parse(&words("--desktop"), Some("drm"), false),
        parse(&words("--install-login-session"), None, false),
        parse(&words("--uninstall-login-session"), None, false),
    ] {
        let refused = refused.expect_err("only Linux has login sessions");
        assert!(
            refused.contains("--desktop runs the desktop shell in a window"),
            "refusing what only Linux has points at --desktop: {refused}"
        );
    }
}
