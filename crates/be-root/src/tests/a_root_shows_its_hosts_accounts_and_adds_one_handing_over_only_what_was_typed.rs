use crate::{DIALOG_LAYER, DIALOG_SURFACE, ONBOARDING_LAYER, ONBOARDING_SURFACE};
use be_lib_geometry::pos2;
use be_lib_ui_types::input::{ImeEvent, Input};
use be_lib_ui_types::{Key, Modifiers};
use be_wasm_root_api::{
    AccountRow, BrowserSignIn, CoreCommand, CoreView, CoreWait, DisplayQuestion, HostView,
    NewAccount, SigningIn,
};

use super::*;

/// The block stack's view while it waits for an account, with `accounts`.
fn choosing(accounts: Vec<AccountRow>) -> HostView {
    HostView {
        stack: CoreView {
            waits_for: Some(CoreWait::Account),
            accounts,
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

/// An account kept on this device alone.
fn ada() -> AccountRow {
    AccountRow {
        key: "local\u{0}ada".to_owned(),
        name: "Ada".to_owned(),
        email: String::new(),
        server: None,
        has_last_organization: false,
        current: false,
        organizations: Vec::new(),
    }
}

/// An account on a server, in an organization.
fn grace() -> AccountRow {
    AccountRow {
        key: "https://example.com\u{0}grace".to_owned(),
        name: "Grace".to_owned(),
        email: "grace@example.com".to_owned(),
        server: Some("https://example.com".to_owned()),
        has_last_organization: true,
        current: false,
        organizations: vec!["Analytical Engines".to_owned()],
    }
}

/// Hands the root `events` and draws a few frames, answering what it asked of the block stack.
fn asks(root: &mut Root, time: &mut u64, events: Vec<be_lib_ui_types::input::Timed>) -> Vec<Asked> {
    root.input(None, be_lib_ui_types::input::encode(&events))
        .expect("the root takes input");
    for _ in 0..4 {
        *time += 1;
        step(root, *time);
    }
    taken(root)
}

/// `text` committed through the input method into the focused field.
fn typed(text: &str) -> Vec<be_lib_ui_types::input::Timed> {
    [ImeEvent::Enabled, ImeEvent::CommitText(text.to_owned())]
        .into_iter()
        .map(|event| Input::Ime(event).into())
        .collect()
}

/// What the root paints `surface` with, a few frames from `*time` on.
fn painting_of(root: &mut Root, time: &mut u64, surface: u32) -> beui_paint_format::Painting {
    for _ in 0..3 {
        *time += 1;
        step(root, *time);
    }
    own_paintings(root, *time)
        .into_iter()
        .find(|(id, _)| *id == u64::from(surface))
        .map(|(_, painting)| painting)
        .expect("the root paints the surface")
}

#[test]
fn a_root_shows_its_hosts_accounts_and_adds_one_handing_over_only_what_was_typed() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);
    show_core(&mut root, choosing(vec![ada(), grace()]));
    let shown = until(
        &mut root,
        &mut time,
        Vec::new(),
        "while the block stack waits for an account, the accounts show",
        |done| layer_of(done, ONBOARDING_LAYER).is_some(),
    );
    let layer = layer_of(&shown, ONBOARDING_LAYER).expect("the accounts show");
    assert!(
        layer.input.captures && layer.input.focuses,
        "the accounts take every press and the focus"
    );
    beui_paint_snapshot::assert_painting(
        "a_root_shows_its_hosts_accounts",
        painting_of(&mut root, &mut time, ONBOARDING_SURFACE),
    );

    // Open, and the chevron beside it, open the account, back where it was or choosing.
    let commands = asks(&mut root, &mut time, click(pos2(528.0, 175.0)));
    assert!(
        matches!(commands.as_slice(), [Asked::Core(CoreCommand::OpenAccount(key))] if *key == ada().key),
        "Open opens the account: {commands:?}"
    );
    let commands = asks(&mut root, &mut time, click(pos2(582.0, 175.0)));
    assert!(
        matches!(commands.as_slice(), [Asked::Core(CoreCommand::ChooseOrganization(key))] if *key == ada().key),
        "the chevron opens it choosing its organization: {commands:?}"
    );

    // Removing one kept on this device alone asks first.
    let commands = asks(&mut root, &mut time, click(pos2(582.0, 117.0)));
    assert!(commands.is_empty(), "{commands:?}");
    let commands = asks(&mut root, &mut time, click(pos2(643.0, 151.0)));
    assert!(commands.is_empty(), "asking removes nothing: {commands:?}");
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "removing an account kept on this device alone asks first",
        |done| layer_of(done, DIALOG_LAYER).is_some(),
    );
    beui_paint_snapshot::assert_painting(
        "a_root_asks_before_removing_an_account_kept_on_this_device",
        painting_of(&mut root, &mut time, DIALOG_SURFACE),
    );
    let _ = asks(&mut root, &mut time, chord(Key::Tab, Modifiers::NONE));
    let commands = asks(&mut root, &mut time, chord(Key::Enter, Modifiers::NONE));
    assert!(
        matches!(commands.as_slice(), [Asked::Core(CoreCommand::ForgetAccount(key))] if *key == ada().key),
        "confirmed, it is forgotten: {commands:?}"
    );

    // With no accounts, Add account opens the dialog, which starts afresh.
    show_core(&mut root, choosing(Vec::new()));
    let _ = asks(&mut root, &mut time, Vec::new());
    let _ = asks(&mut root, &mut time, chord(Key::Tab, Modifiers::NONE));
    let commands = asks(&mut root, &mut time, chord(Key::Enter, Modifiers::NONE));
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::CancelSignIn)]
        ),
        "opening the dialog drops what was being added: {commands:?}"
    );
    beui_paint_snapshot::assert_painting(
        "a_root_adds_an_account",
        painting_of(&mut root, &mut time, DIALOG_SURFACE),
    );

    // To a server: its address, and the gateway token, which crosses inside the command alone.
    let commands = asks(&mut root, &mut time, click(pos2(285.0, 328.0)));
    assert!(commands.is_empty(), "{commands:?}");
    let _ = asks(&mut root, &mut time, typed("https://example.com"));
    let _ = asks(&mut root, &mut time, chord(Key::Tab, Modifiers::NONE));
    let _ = asks(&mut root, &mut time, typed("s3cret"));
    let commands = asks(&mut root, &mut time, chord(Key::Enter, Modifiers::NONE));
    match commands.as_slice() {
        [Asked::Core(CoreCommand::AddAccount(NewAccount::Server(server)))] => {
            assert_eq!(server.url, "https://example.com");
            assert_eq!(
                server.gateway.as_ref().map(|gateway| gateway.as_bytes()),
                Some(&b"s3cret"[..]),
                "the gateway token is handed over as typed"
            );
        }
        other => panic!("Continue adds the account on the server: {other:?}"),
    }

    // While it connects, then while the person signs in in their browser.
    show_core(&mut root, {
        let base = choosing(Vec::new());
        HostView {
            stack: CoreView {
                signing_in: Some(SigningIn { browser: None }),
                ..base.stack
            },
            ..base
        }
    });
    let _ = asks(&mut root, &mut time, Vec::new());
    show_core(&mut root, {
        let base = choosing(Vec::new());
        HostView {
            stack: CoreView {
                signing_in: Some(SigningIn {
                    browser: Some(BrowserSignIn {
                        url: "https://example.com/auth".to_owned(),
                        code: "WXYZ-1234".to_owned(),
                    }),
                }),
                ..base.stack
            },
            ..base
        }
    });
    let signing_in = painting_of(&mut root, &mut time, DIALOG_SURFACE);
    beui_paint_snapshot::assert_painting(
        "a_root_waits_for_its_hosts_browser_sign_in",
        signing_in.clone(),
    );
    let commands = asks(&mut root, &mut time, chord(Key::Enter, Modifiers::NONE));
    assert!(
        matches!(commands.as_slice(), [Asked::Page(page, true)] if page == "https://example.com/auth"),
        "Open browser opens the sign-in's page: {commands:?}"
    );

    // The host's question of keeping display settings replaces it without stopping the sign-in,
    // which shows again once the question goes.
    root.show_displays(Some(DisplayQuestion {
        round: 1,
        revert_at: time + 15_000_000_000,
    }));
    let commands = asks(&mut root, &mut time, Vec::new());
    assert!(
        commands.is_empty(),
        "the question stops no sign-in: {commands:?}"
    );
    assert_ne!(
        painting_of(&mut root, &mut time, DIALOG_SURFACE),
        signing_in,
        "the question shows in the dialog's place"
    );
    let _ = asks(&mut root, &mut time, chord(Key::Enter, Modifiers::NONE));
    assert_eq!(root.take_display_answers(), vec![(1, true)]);
    root.show_displays(None);
    let commands = asks(&mut root, &mut time, Vec::new());
    assert!(
        commands.is_empty(),
        "resumed, it starts nothing afresh: {commands:?}"
    );
    assert_eq!(
        painting_of(&mut root, &mut time, DIALOG_SURFACE),
        signing_in,
        "once the question goes, the sign-in shows again"
    );

    // Closing it stops adding.
    let commands = asks(&mut root, &mut time, chord(Key::Escape, Modifiers::NONE));
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::CancelSignIn)]
        ),
        "closing the dialog stops the sign-in: {commands:?}"
    );
    show_core(&mut root, choosing(Vec::new()));
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "closed, the dialog goes",
        |done| layer_of(done, DIALOG_LAYER).is_none() && layer_of(done, ONBOARDING_LAYER).is_some(),
    );

    // On this device, under a name; once added, the dialog closes by itself, stopping nothing.
    let commands = asks(&mut root, &mut time, chord(Key::Enter, Modifiers::NONE));
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::CancelSignIn)]
        ),
        "Add account opens the dialog again, the focus back on it: {commands:?}"
    );
    // A host that keeps its data in a browser (the web page) says the account lives there alone.
    show_core(
        &mut root,
        HostView {
            kept_in_browser: true,
            ..choosing(Vec::new())
        },
    );
    let _ = asks(&mut root, &mut time, click(pos2(283.0, 272.0)));
    beui_paint_snapshot::assert_painting(
        "a_root_says_a_local_account_made_in_a_browser_lives_in_it_alone",
        painting_of(&mut root, &mut time, DIALOG_SURFACE),
    );
    let _ = asks(&mut root, &mut time, typed("Lin"));
    let commands = asks(&mut root, &mut time, chord(Key::Enter, Modifiers::NONE));
    assert!(
        matches!(commands.as_slice(), [Asked::Core(CoreCommand::AddAccount(NewAccount::Local(name)))] if name == "Lin"),
        "Create account adds one on this device: {commands:?}"
    );
    let lin = AccountRow {
        key: "local\u{0}lin".to_owned(),
        name: "Lin".to_owned(),
        ..ada()
    };
    show_core(&mut root, choosing(vec![lin]));
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "added, the dialog closes",
        |done| layer_of(done, DIALOG_LAYER).is_none(),
    );
    assert!(
        taken(&mut root).is_empty(),
        "the dialog closed for the account added stops nothing"
    );

    // Once the block stack has an account open, the accounts go.
    show_core(&mut root, {
        let base = choosing(Vec::new());
        HostView {
            stack: CoreView {
                waits_for: None,
                ..base.stack
            },
            ..base
        }
    });
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "an account open, the accounts go",
        |done| layer_of(done, ONBOARDING_LAYER).is_none(),
    );
}
