use crate::{DIALOG_LAYER, DIALOG_SURFACE};
use be_lib_ui_types::{Key, Modifiers};
use be_wasm_root_api::{CoreCommand, CoreView, HostView, Refusal, SetAside, UnsentEdit};

use super::*;

const NOTES: [u8; 16] = [1; 16];
const PLAN: [u8; 16] = [2; 16];
const DRAFT: [u8; 16] = [3; 16];

/// The block stack's view with `unsent` set aside.
fn view(unsent: Vec<UnsentEdit>) -> HostView {
    HostView {
        stack: CoreView {
            unsent,
            ..CoreView::default()
        },
        ..HostView::default()
    }
}

/// A block whose edits went unsent when its access was lost, which may be edited again.
fn notes() -> UnsentEdit {
    UnsentEdit {
        block: NOTES,
        name: Some("Notes".to_owned()),
        offerable: true,
        aside: None,
        kept_edits: 2,
    }
}

/// A block, with no name, whose edits the server refused.
fn plan() -> UnsentEdit {
    UnsentEdit {
        block: PLAN,
        name: None,
        offerable: false,
        aside: Some(SetAside::Refused(Refusal::OverQuota)),
        kept_edits: 0,
    }
}

/// A block whose edits could not be locked again while the server kept its access log back,
/// to restore later.
fn draft() -> UnsentEdit {
    UnsentEdit {
        block: DRAFT,
        name: Some("Draft".to_owned()),
        offerable: true,
        aside: Some(SetAside::Withheld),
        kept_edits: 1,
    }
}

/// Presses `key` with no modifiers, drawing a few frames after.
fn press(root: &mut Root, time: &mut u64, key: Key) {
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(key, Modifiers::NONE)),
    )
    .expect("the root takes input");
    for _ in 0..3 {
        *time += 1;
        step(root, *time);
    }
}

/// What the root paints its dialog with, a few frames from `*time` on.
fn dialog_painting(root: &mut Root, time: &mut u64) -> beui_paint_format::Painting {
    for _ in 0..3 {
        *time += 1;
        step(root, *time);
    }
    own_paintings(root, *time)
        .into_iter()
        .find(|(surface, _)| *surface == u64::from(DIALOG_SURFACE))
        .map(|(_, painting)| painting)
        .expect("the root paints its dialog")
}

#[test]
fn a_root_lists_its_hosts_unsent_edits_and_asks_before_discarding_one() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);
    show_core(&mut root, view(vec![notes(), plan(), draft()]));

    // The menu's Unsent edits opens the list, over its scrim, taking the focus.
    let opened = menu(&mut root, &mut time, Entry::Unsent);
    assert!(opened.is_empty(), "opening it asks nothing: {opened:?}");
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "the menu opens the list of unsent edits",
        |done| layer_of(done, DIALOG_LAYER).is_some(),
    );
    beui_paint_snapshot::assert_painting(
        "a_root_lists_its_hosts_unsent_edits",
        dialog_painting(&mut root, &mut time),
    );

    // Restore, the first of the first block's buttons, sends its edits again.
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Enter);
    assert!(
        matches!(
            taken(&mut root).as_slice(),
            [Asked::Core(CoreCommand::RestoreUnsent(NOTES))]
        ),
        "Restore asks the block stack to send the block's edits again"
    );

    // Discard asks first, discarding nothing until confirmed.
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Enter);
    beui_paint_snapshot::assert_painting(
        "a_root_asks_before_discarding_unsent_edits",
        dialog_painting(&mut root, &mut time),
    );
    assert!(taken(&mut root).is_empty(), "asking discards nothing");

    // Escape cancels the question, discarding nothing, and leaves the list open.
    press(&mut root, &mut time, Key::Escape);
    assert!(
        taken(&mut root).is_empty(),
        "cancelled, nothing is discarded"
    );
    assert!(
        layer_of(&step(&mut root, time), DIALOG_LAYER).is_some(),
        "the list stays open"
    );

    // Confirmed, the block's edits are discarded.
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Enter);
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Enter);
    assert!(
        matches!(
            taken(&mut root).as_slice(),
            [Asked::Core(CoreCommand::DiscardUnsent(NOTES))]
        ),
        "confirming discards the block's edits"
    );

    // A block that leaves the list while its question is asked takes the question with it.
    show_core(&mut root, view(vec![plan()]));
    let listed = dialog_painting(&mut root, &mut time);
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Tab);
    press(&mut root, &mut time, Key::Enter);
    let asking = dialog_painting(&mut root, &mut time);
    assert_ne!(listed, asking, "Discard asks about the block left");
    show_core(&mut root, view(Vec::new()));
    assert_ne!(
        dialog_painting(&mut root, &mut time),
        asking,
        "its block gone, the question goes"
    );
    press(&mut root, &mut time, Key::Enter);
    assert!(
        taken(&mut root).is_empty(),
        "a question whose block left the list discards nothing"
    );

    // Escape closes the list.
    until(
        &mut root,
        &mut time,
        chord(Key::Escape, Modifiers::NONE),
        "Escape closes the list",
        |done| layer_of(done, DIALOG_LAYER).is_none(),
    );
}
