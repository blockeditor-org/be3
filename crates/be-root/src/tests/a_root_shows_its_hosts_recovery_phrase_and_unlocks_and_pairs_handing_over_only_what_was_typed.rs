use crate::{DIALOG_LAYER, DIALOG_SURFACE, ONBOARDING_LAYER, ONBOARDING_SURFACE};
use be_lib_geometry::pos2;
use be_lib_ui_types::input::{ImeEvent, Input};
use be_lib_ui_types::{Key, Modifiers};
use be_wasm_root_api::{
    CoreCommand, CoreFailure, CoreSecret, CoreView, CoreWait, HostCommand, HostView,
    PairingRequest, RecoveryArea, SecretCommand, UnlockArea,
};

use super::*;

const PHRASE: &str = "apple banana cherry date elder fig grape hazel iris juniper kale lime";

fn asks(root: &mut Root, time: &mut u64, events: Vec<be_lib_ui_types::input::Timed>) -> Vec<Asked> {
    if !events.is_empty() {
        root.input(None, be_lib_ui_types::input::encode(&events))
            .expect("the root takes input");
    }
    for _ in 0..4 {
        *time += 1;
        step(root, *time);
    }
    taken(root)
}

fn key(key: Key) -> Vec<be_lib_ui_types::input::Timed> {
    chord(key, Modifiers::NONE)
}

fn typed(text: &str) -> Vec<be_lib_ui_types::input::Timed> {
    [ImeEvent::Enabled, ImeEvent::CommitText(text.to_owned())]
        .into_iter()
        .map(|event| Input::Ime(event).into())
        .collect()
}

fn painting(root: &mut Root, time: &mut u64, surface: u32) -> beui_paint_format::Painting {
    let _ = asks(root, time, Vec::new());
    own_paintings(root, *time)
        .into_iter()
        .find(|(id, _)| *id == u64::from(surface))
        .map(|(_, painting)| painting)
        .expect("the root paints the surface")
}

/// The one secret the root asks for in a few frames.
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

fn recovery() -> HostView {
    HostView {
        stack: CoreView {
            waits_for: Some(CoreWait::Recovery),
            recovery: RecoveryArea {
                words: 12,
                checked: vec![2, 5, 9],
                replacing: false,
                busy: false,
                error: None,
            },
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

fn unlock() -> HostView {
    HostView {
        stack: CoreView {
            waits_for: Some(CoreWait::Unlock),
            unlock: UnlockArea {
                account: "Ada".to_owned(),
                pairing: false,
                error: None,
            },
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

fn failed() -> HostView {
    HostView {
        failure: Some(CoreFailure {
            message: "This device's copy of the blocks cannot be read.".to_owned(),
        }),
        ..HostView::default()
    }
}

#[test]
fn a_root_shows_its_hosts_recovery_phrase_and_unlocks_and_pairs_handing_over_only_what_was_typed() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);

    // Waiting for the phrase to be written down, the root asks for it, once, and shows it.
    show_core(&mut root, recovery());
    let (id, asked) = requested(&mut root, &mut time);
    assert!(matches!(asked, SecretCommand::RecoveryPhrase), "{asked:?}");
    root.answer_secret(
        id,
        Some(CoreSecret::Phrase(Password::from(PHRASE.to_owned()))),
    );
    beui_paint_snapshot::assert_painting(
        "a_root_shows_its_hosts_recovery_phrase",
        painting(&mut root, &mut time, ONBOARDING_SURFACE),
    );

    // The words at the checked positions, a field each, cross as typed, in order and separated
    // by spaces, inside the command alone.
    for (at, word) in [(316.0, "banana"), (388.0, "elder"), (460.0, "iris")] {
        let _ = asks(&mut root, &mut time, click(pos2(400.0, at)));
        let _ = asks(&mut root, &mut time, typed(word));
    }
    let commands = asks(&mut root, &mut time, key(Key::Enter));
    match commands.as_slice() {
        [Asked::Core(CoreCommand::ConfirmRecovery(words))] => {
            assert_eq!(words.as_bytes(), b"banana elder iris");
        }
        other => panic!("the words confirm the phrase: {other:?}"),
    }

    // Unlocking with the phrase, or pairing: the code comes back once, and shows.
    show_core(&mut root, unlock());
    beui_paint_snapshot::assert_painting(
        "a_root_unlocks_its_hosts_keys",
        painting(&mut root, &mut time, ONBOARDING_SURFACE),
    );
    let _ = asks(&mut root, &mut time, click(pos2(400.0, 146.0)));
    let _ = asks(&mut root, &mut time, typed(PHRASE));
    let commands = asks(&mut root, &mut time, click(pos2(574.0, 187.0)));
    match commands.as_slice() {
        [Asked::Core(CoreCommand::UnlockWithPhrase(phrase))] => {
            assert_eq!(phrase.as_bytes(), PHRASE.as_bytes())
        }
        other => panic!("Unlock hands over the phrase: {other:?}"),
    }
    root.input(
        None,
        be_lib_ui_types::input::encode(&click(pos2(555.0, 269.0))),
    )
    .expect("the root takes input");
    let (id, asked) = requested(&mut root, &mut time);
    assert!(matches!(asked, SecretCommand::PairingCode), "{asked:?}");
    root.answer_secret(
        id,
        Some(CoreSecret::Code(Password::from("482-913".to_owned()))),
    );
    beui_paint_snapshot::assert_painting(
        "a_root_shows_its_hosts_pairing_code",
        painting(&mut root, &mut time, ONBOARDING_SURFACE),
    );

    // After a failure: Restart, Copy its message, Exit, or deleting the client database,
    // asked first.
    // Deleting this device's copy would lose 3 changes, as the stack's saving says.
    root.show_saving(be_wasm_root_api::SavingState {
        generation: 0,
        unsaved: true,
        saves: 0,
        unsent: 0,
        losing: 3,
        sync: be_wasm_root_api::SyncState::Saved,
    });
    show_core(&mut root, failed());
    beui_paint_snapshot::assert_painting(
        "a_root_shows_its_hosts_failure",
        painting(&mut root, &mut time, ONBOARDING_SURFACE),
    );
    let commands = asks(&mut root, &mut time, click(pos2(225.0, 327.0)));
    assert!(
        matches!(commands.as_slice(), [Asked::Host(HostCommand::Restart)]),
        "{commands:?}"
    );
    let commands = asks(&mut root, &mut time, click(pos2(306.0, 327.0)));
    assert!(commands.is_empty(), "{commands:?}");
    assert_eq!(root.take_copies().len(), 1, "Copy copies the message");
    let commands = asks(&mut root, &mut time, click(pos2(576.0, 327.0)));
    assert!(
        matches!(commands.as_slice(), [Asked::Host(HostCommand::Exit)]),
        "{commands:?}"
    );
    let commands = asks(&mut root, &mut time, click(pos2(443.0, 327.0)));
    assert!(commands.is_empty(), "asking deletes nothing: {commands:?}");
    beui_paint_snapshot::assert_painting(
        "a_root_asks_before_deleting_its_hosts_local_copy",
        painting(&mut root, &mut time, ONBOARDING_SURFACE),
    );
    show_core(
        &mut root,
        HostView {
            stack: CoreView {
                pairing: vec![PairingRequest {
                    id: 7,
                    device: "Laptop".to_owned(),
                    refused: None,
                }],
                ..CoreView::default()
            },
            ..HostView::default()
        },
    );
    beui_paint_snapshot::assert_painting(
        "a_root_asks_to_pair_a_device",
        painting(&mut root, &mut time, DIALOG_SURFACE),
    );
    // The code that device shows crosses as typed; Ignore puts the request aside for good.
    let _ = asks(&mut root, &mut time, click(pos2(400.0, 312.0)));
    let _ = asks(&mut root, &mut time, typed("482913"));
    let commands = asks(&mut root, &mut time, key(Key::Enter));
    match commands.as_slice() {
        [Asked::Core(CoreCommand::ApprovePairing(approval))] => {
            assert_eq!(approval.id, 7);
            assert_eq!(approval.code.as_bytes(), b"482913");
        }
        other => panic!("Approve approves it with the code typed: {other:?}"),
    }
    let commands = asks(&mut root, &mut time, key(Key::Escape));
    assert!(
        commands.is_empty(),
        "Ignore asks nothing of the host: {commands:?}"
    );
    time += 1;
    assert!(
        layer_of(&step(&mut root, time), DIALOG_LAYER).is_none(),
        "put aside, the request is asked about no more, though still listed"
    );

    // Once nothing waits, the onboarding goes.
    time += 1;
    assert!(layer_of(&step(&mut root, time), ONBOARDING_LAYER).is_none());
}
