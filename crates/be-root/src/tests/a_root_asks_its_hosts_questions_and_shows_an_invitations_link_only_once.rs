use crate::{DIALOG_LAYER, DIALOG_SURFACE};
use be_lib_geometry::pos2;
use be_lib_ui_types::{Key, Modifiers};
use be_wasm_root_api::{
    BrowserSignIn, CoreCommand, CoreSecret, CoreView, HostCommand, HostView, InvitationRow,
    InvitationState, InvitationsArea, Reauthenticating, SavingState, SecretCommand, SigningIn,
    SyncState,
};

use super::*;

const MINE: [u8; 16] = [8; 16];
const LINK: &str = "https://example.com/invite#a-secret";

/// Hands the root `key` and draws a few frames, answering what it asked of the block stack.
fn press(root: &mut Root, time: &mut u64, key: Key) -> Vec<Asked> {
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(key, Modifiers::NONE)),
    )
    .expect("the root takes input");
    settle(root, time)
}

/// Draws a few frames, answering what the root asked of the block stack.
fn settle(root: &mut Root, time: &mut u64) -> Vec<Asked> {
    for _ in 0..4 {
        *time += 1;
        step(root, *time);
    }
    taken(root)
}

/// Draws frames until the root asks for a secret, answering the one request.
fn requested(root: &mut Root, time: &mut u64) -> (u64, SecretCommand) {
    let asked: Vec<_> = (0..6)
        .flat_map(|_| {
            *time += 1;
            step(root, *time);
            root.take_secret_requests()
        })
        .collect();
    match <[_; 1]>::try_from(asked) {
        Ok([asked]) => asked,
        Err(asked) => panic!("the root asks for one secret: {asked:?}"),
    }
}

/// Whether the root shows its dialog now.
fn shows_dialog(root: &mut Root, time: &mut u64) -> bool {
    *time += 1;
    layer_of(&step(root, *time), DIALOG_LAYER).is_some()
}

/// What the root paints its dialog with, a few frames from `*time` on.
fn dialog_painting(root: &mut Root, time: &mut u64) -> beui_paint_format::Painting {
    let _ = settle(root, time);
    own_paintings(root, *time)
        .into_iter()
        .find(|(id, _)| *id == u64::from(DIALOG_SURFACE))
        .map(|(_, painting)| painting)
        .expect("the root paints its dialog")
}

/// The host, its stack waiting for the person to discard unsaved changes before switching
/// organizations, or not.
fn switch_discards(waits: bool) -> HostView {
    HostView {
        stack: CoreView {
            switch_discards: waits,
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

/// Whether the changes are saved, as the host shows it.
fn saving(unsaved: bool, generation: u64) -> SavingState {
    SavingState {
        generation,
        unsaved,
        saves: 0,
        unsent: 0,
        losing: 0,
        sync: SyncState::Saved,
    }
}

fn reauthenticating(signing_in: Option<SigningIn>) -> HostView {
    HostView {
        stack: CoreView {
            reauthenticating: Some(Reauthenticating {
                key: "https://example.com\u{0}grace".to_owned(),
                name: "Grace".to_owned(),
                busy: signing_in.is_some(),
                error: None,
            }),
            signing_in,
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

fn invitations() -> HostView {
    HostView {
        stack: CoreView {
            organization: Some("Analytical Engines".to_owned()),
            administrator: true,
            invitations: InvitationsArea {
                listed: true,
                rows: vec![
                    InvitationRow {
                        id: MINE,
                        state: InvitationState::Waiting,
                        inviter: "Ada".to_owned(),
                        accepter: None,
                        created: 1_763_000_000_000,
                        opened: None,
                        expires: 1_763_600_000_000,
                        ended: None,
                        has_link: true,
                    },
                    InvitationRow {
                        id: [9; 16],
                        state: InvitationState::Accepted,
                        inviter: "Ada".to_owned(),
                        accepter: Some("Grace".to_owned()),
                        created: 1_762_000_000_000,
                        opened: Some(1_762_100_000_000),
                        expires: 1_762_600_000_000,
                        ended: Some(1_762_200_000_000),
                        has_link: false,
                    },
                ],
                busy: false,
                error: None,
            },
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

#[test]
fn a_root_asks_its_hosts_questions_and_shows_an_invitations_link_only_once() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);

    // The stack waits for the person to discard unsaved changes before switching
    // organizations: Escape keeps them.
    show_core(&mut root, switch_discards(true));
    beui_paint_snapshot::assert_painting(
        "a_root_asks_before_its_host_discards_unsaved_changes",
        dialog_painting(&mut root, &mut time),
    );
    let commands = press(&mut root, &mut time, Key::Escape);
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::CancelDiscard)]
        ),
        "Escape keeps the changes: {commands:?}"
    );
    show_core(&mut root, switch_discards(false));
    assert!(
        !shows_dialog(&mut root, &mut time),
        "answered, the question goes"
    );

    // Asked to close while changes are not saved, the root asks itself: confirmed, it closes
    // the host, and the question goes asking nothing more.
    root.show_saving(saving(true, 1));
    root.ask_close();
    let _ = settle(&mut root, &mut time);
    assert!(
        shows_dialog(&mut root, &mut time),
        "the root asks before it closes"
    );
    let _ = press(&mut root, &mut time, Key::Tab);
    let commands = press(&mut root, &mut time, Key::Enter);
    assert!(
        matches!(commands.as_slice(), [Asked::Host(HostCommand::Close)]),
        "Discard and close closes the host: {commands:?}"
    );
    let commands = settle(&mut root, &mut time);
    assert!(commands.is_empty(), "{commands:?}");
    assert!(!shows_dialog(&mut root, &mut time));

    // With every change saved, asked to close, it closes at once.
    root.show_saving(saving(false, 2));
    root.ask_close();
    let commands = settle(&mut root, &mut time);
    assert!(
        matches!(commands.as_slice(), [Asked::Host(HostCommand::Close)]),
        "with nothing to discard it closes the host: {commands:?}"
    );
    assert!(!shows_dialog(&mut root, &mut time));

    // Withdrawn unanswered, the stack's question goes answering nothing.
    show_core(&mut root, switch_discards(true));
    let _ = settle(&mut root, &mut time);
    show_core(&mut root, switch_discards(false));
    let commands = settle(&mut root, &mut time);
    assert!(
        commands.is_empty(),
        "a withdrawn question answers nothing: {commands:?}"
    );
    assert!(!shows_dialog(&mut root, &mut time));

    // An account's sign-in ended: Continue in browser signs in again, which shows as adding
    // an account does, and closes once done, stopping nothing.
    show_core(&mut root, reauthenticating(None));
    beui_paint_snapshot::assert_painting(
        "a_root_asks_to_sign_in_again_to_its_hosts_account",
        dialog_painting(&mut root, &mut time),
    );
    let commands = press(&mut root, &mut time, Key::Enter);
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::Reauthenticate)]
        ),
        "Continue in browser signs in again: {commands:?}"
    );
    show_core(
        &mut root,
        reauthenticating(Some(SigningIn {
            browser: Some(BrowserSignIn {
                url: "https://example.com/auth".to_owned(),
                code: "WXYZ-1234".to_owned(),
            }),
        })),
    );
    let commands = settle(&mut root, &mut time);
    assert!(
        commands.is_empty(),
        "the sign-in shows, stopping nothing: {commands:?}"
    );
    assert!(shows_dialog(&mut root, &mut time));
    show_core(&mut root, HostView::default());
    let commands = settle(&mut root, &mut time);
    assert!(
        commands.is_empty(),
        "signed in again, nothing is stopped: {commands:?}"
    );
    assert!(
        !shows_dialog(&mut root, &mut time),
        "signed in again, the dialog goes"
    );

    // Closing the question leaves the account for the accounts, as be-host's own does.
    show_core(&mut root, reauthenticating(None));
    let _ = settle(&mut root, &mut time);
    let commands = press(&mut root, &mut time, Key::Escape);
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::SwitchAccount)]
        ),
        "closed, it switches account: {commands:?}"
    );
    show_core(&mut root, invitations());
    let _ = settle(&mut root, &mut time);

    // An administrator's menu lists the invitations, which hold no link.
    let commands = menu(&mut root, &mut time, Entry::Invitations);
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::ListInvitations)]
        ),
        "opening them lists them: {commands:?}"
    );
    show_core(&mut root, invitations());
    let listed = dialog_painting(&mut root, &mut time);
    beui_paint_snapshot::assert_painting("a_root_lists_its_hosts_invitations", listed.clone());

    // New link asks for one, whose link comes back once, as the request's answer.
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(Key::Enter, Modifiers::NONE)),
    )
    .expect("the root takes input");
    let made = requested(&mut root, &mut time);
    assert!(matches!(made.1, SecretCommand::InviteMember), "{made:?}");
    // While one is asked, it asks for no other.
    let _ = press(&mut root, &mut time, Key::Enter);
    let _ = settle(&mut root, &mut time);
    assert!(
        root.take_secret_requests().is_empty(),
        "one request at a time"
    );
    root.answer_secret(
        made.0,
        Some(CoreSecret::Link(Password::from(LINK.to_owned()))),
    );
    let shown = dialog_painting(&mut root, &mut time);
    beui_paint_snapshot::assert_painting("a_root_shows_an_invitations_link", shown.clone());
    // Answered again, an id waits for nothing: the root shows only what it asked for.
    root.answer_secret(
        made.0,
        Some(CoreSecret::Link(Password::from("stray".to_owned()))),
    );
    assert_eq!(dialog_painting(&mut root, &mut time), shown);

    // Copy puts it on the host's clipboard, as the person asked.
    let _ = press(&mut root, &mut time, Key::Enter);
    let copied = root.take_copies();
    assert_eq!(copied.len(), 1, "Copy copies the link once");

    // Done drops it, back in the list. A row's Show link asks for its link again; one the host
    // could not make (answered with nothing) shows none, the list asking afresh.
    root.input(
        None,
        be_lib_ui_types::input::encode(&click(pos2(193.0, 487.0))),
    )
    .expect("the root takes input");
    assert_eq!(
        dialog_painting(&mut root, &mut time),
        listed,
        "Done drops the link"
    );
    let _ = taken(&mut root);
    let _ = settle(&mut root, &mut time);
    root.input(
        None,
        be_lib_ui_types::input::encode(&click(pos2(505.0, 297.0))),
    )
    .expect("the root takes input");
    let again = requested(&mut root, &mut time);
    assert!(
        matches!(again.1, SecretCommand::InvitationLink(MINE)),
        "{again:?}"
    );
    root.answer_secret(again.0, None);
    assert_ne!(
        dialog_painting(&mut root, &mut time),
        shown,
        "a link not made shows none"
    );
    // Answered, it may ask again.
    root.input(
        None,
        be_lib_ui_types::input::encode(&click(pos2(505.0, 297.0))),
    )
    .expect("the root takes input");
    let retried = requested(&mut root, &mut time);
    assert!(
        matches!(retried.1, SecretCommand::InvitationLink(MINE)),
        "{retried:?}"
    );
    root.answer_secret(retried.0, None);
    let commands = settle(&mut root, &mut time);
    assert!(commands.is_empty(), "{commands:?}");
    root.input(
        None,
        be_lib_ui_types::input::encode(&click(pos2(599.0, 297.0))),
    )
    .expect("the root takes input");
    let commands = settle(&mut root, &mut time);
    assert!(
        matches!(
            commands.as_slice(),
            [Asked::Core(CoreCommand::RevokeInvitation(MINE))]
        ),
        "Revoke revokes it: {commands:?}"
    );

    // A request whose dialog closed before the host took it never reaches the host.
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(Key::Enter, Modifiers::NONE)),
    )
    .expect("the root takes input");
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(Key::Escape, Modifiers::NONE)),
    )
    .expect("the root takes input");
    let _ = settle(&mut root, &mut time);
    assert!(
        root.take_secret_requests().is_empty(),
        "a request cancelled before the host took it is never made"
    );
    assert!(!shows_dialog(&mut root, &mut time));
    let _ = menu(&mut root, &mut time, Entry::Invitations);

    // Closed, the link goes: opened again, the invitations show without it.
    let _ = press(&mut root, &mut time, Key::Escape);
    assert!(!shows_dialog(&mut root, &mut time));
    let commands = menu(&mut root, &mut time, Entry::Invitations);
    assert!(matches!(
        commands.as_slice(),
        [Asked::Core(CoreCommand::ListInvitations)]
    ));
    assert_eq!(
        dialog_painting(&mut root, &mut time),
        listed,
        "reopened, the invitations hold no link"
    );
}
