use be_lib_ui_types::input::{ImeEvent, Input};
use be_lib_ui_types::{Key, Modifiers};
use be_wasm_stack_api::SessionSettings;

use super::*;
use crate::{PALETTE_LAYER, ROOT_LAYER, TOAST_LAYER};

/// On a new device with nobody signed in there is no stack to read the settings from and none
/// kept: the session turns its displays off and locks as the settings' defaults say. A theme no
/// stack saved is undone, and not kept for the next start.
#[test]
fn a_root_reaching_no_settings_goes_by_the_defaults() {
    let mut root = embedding();
    let base = Instant::now();
    let mut time = 1;
    let backdrop = |done: &FrameDone| layer_of(done, ROOT_LAYER).and_then(|layer| layer.fill);
    let before = backdrop(&step(&mut root, time));
    assert!(
        before.is_some(),
        "the theme's background shows under everything"
    );
    let opened = chord(
        Key::P,
        Modifiers {
            shift: true,
            ..Modifiers::CTRL
        },
    );
    let _ = until(&mut root, &mut time, opened, "the palette opens", |done| {
        layer_of(done, PALETTE_LAYER).is_some()
    });
    let typed = [ImeEvent::Enabled, ImeEvent::CommitText("Theme".to_owned())];
    let typed = typed.map(|event| Input::Ime(event).into()).to_vec();
    hand(&mut root, &mut time, typed);
    let after = until(
        &mut root,
        &mut time,
        chord(Key::Enter, Modifiers::NONE),
        "the root says the theme was not saved",
        |done| layer_of(done, TOAST_LAYER).is_some(),
    );
    assert_eq!(
        backdrop(&after),
        before,
        "the theme before it is drawn again"
    );
    assert_eq!(root.take_kept(), None, "nor is it kept");

    let after = SessionSettings::default()
        .displays_off_after
        .map(Duration::from_secs)
        .expect("never, only when chosen");
    assert_eq!(root.show_idle(base, base), Some(after));
    root.show_idle(base + after - Duration::from_secs(1), base);
    hand(&mut root, &mut time, Vec::new());
    assert!(!root.take_displays_off());
    root.show_idle(base + after, base);
    hand(&mut root, &mut time, Vec::new());
    assert!(root.take_displays_off(), "nobody used it for as long");

    // One started again meanwhile, as after the gpu was lost, counts from the same last use.
    let mut again = embedding();
    let mut time = 1;
    hand(&mut again, &mut time, Vec::new());
    again.show_idle(base + after, base);
    hand(&mut again, &mut time, Vec::new());
    assert!(again.take_displays_off());
    // It turns them off once a use.
    assert_eq!(again.show_idle(base + 2 * after, base), None);
    hand(&mut again, &mut time, Vec::new());
    assert!(!again.take_displays_off());
}
