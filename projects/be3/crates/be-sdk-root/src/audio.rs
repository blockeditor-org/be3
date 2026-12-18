//! The sound of the apps the root embeds (projects/be3/plans/host_as_platform_adapter.md, step 28): what an
//! editor tells its shell to play (`shell-message.play-audio`) the root relays to its host
//! (`be3:root`'s `host.play-audio`), as it relays a copy, under a number it gives each editor's
//! player; how each plays (`host.audio`) it hands the stack's instance, which serves the editor's
//! `audio-status-watch` (`stack.audio-status`).

use std::cell::{Cell, RefCell};

use be_lib_stable_hash::HashMap;
use be_sdk_api::{AudioCommand, EditorInstanceId};
use be_wasm_root_api::host::guest as host;

thread_local! {
    /// Each player, by its number: the app's instance (its `instance` resource's op) and the
    /// editor in it whose player it is, and the status it was last handed.
    static PLAYERS: RefCell<HashMap<u64, Player>> = RefCell::default();
    /// Whether a task watches how the players play (`host.audio`).
    static WATCHING: Cell<bool> = const { Cell::new(false) };
}

struct Player {
    instance: u64,
    editor: EditorInstanceId,
    told: Option<Vec<u8>>,
}

/// The number the root gives the player of `editor` in the app whose handle is `instance`.
fn number(instance: u64, editor: EditorInstanceId) -> u64 {
    std::hash::BuildHasher::hash_one(
        &be_lib_stable_hash::State::default(),
        ("player", instance, editor.0),
    )
}

/// Relays what `editor`, in the app whose handle is `instance`, told its shell to play.
pub(crate) fn play(instance: u64, editor: EditorInstanceId, command: &AudioCommand) {
    let player = number(instance, editor);
    PLAYERS.with_borrow_mut(|players| {
        players.entry(player).or_insert(Player {
            instance,
            editor,
            told: None,
        });
    });
    watch();
    let played = host::play_audio(player, be_wasm_ops::encode(command));
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = played.await;
    });
}

/// The player of `editor` in the app whose handle is `instance` is done with, if it played:
/// the editor closed, or its app stopped.
pub(crate) fn close(instance: u64, editor: EditorInstanceId) {
    let player = number(instance, editor);
    if PLAYERS
        .with_borrow_mut(|players| players.remove(&player))
        .is_none()
    {
        return;
    }
    let closed = host::close_audio(player);
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = closed.await;
    });
}

/// Watches how the players play, once one plays, and hands each change to the stack's
/// instance for the editor whose player it is, until the host stops answering.
fn watch() {
    if WATCHING.replace(true) {
        return;
    }
    be_wasm_ops::guest::spawn(async {
        let mut seen = 0;
        while let Ok(statuses) = host::audio(seen).await {
            seen = statuses.generation;
            for played in statuses.players {
                let told = PLAYERS.with_borrow_mut(|players| {
                    let player = players.get_mut(&played.player)?;
                    (player.told.as_ref() != Some(&played.status)).then(|| {
                        player.told = Some(played.status.clone());
                        (player.instance, player.editor)
                    })
                });
                let Some((instance, editor)) = told else {
                    continue;
                };
                let handed = crate::stack::reached(|stack| {
                    stack.audio_status(instance, editor.0, played.status)
                });
                be_wasm_ops::guest::spawn(async move {
                    // A host that stopped answering stops the root too.
                    let _ = handed.await;
                });
            }
        }
        WATCHING.set(false);
    });
}

/// Every player of the app whose handle is `instance` is done with: the app stopped.
pub(crate) fn close_app(instance: u64) {
    let editors: Vec<EditorInstanceId> = PLAYERS.with_borrow(|players| {
        players
            .values()
            .filter(|player| player.instance == instance)
            .map(|player| player.editor)
            .collect()
    });
    for editor in editors {
        close(instance, editor);
    }
}
