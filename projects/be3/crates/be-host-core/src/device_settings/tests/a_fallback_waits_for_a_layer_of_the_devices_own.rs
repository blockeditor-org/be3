use be_block::display_settings::DisplayMode;

use super::*;

const SMALL: DisplayMode = DisplayMode {
    width: 1920,
    height: 1080,
    refresh_millihertz: 60_000,
};

/// A computer's profile names no display settings of its own: a mode it alone fell back to
/// holds at once and is written once it has them, never to every device's.
#[test]
fn a_fallback_waits_for_a_layer_of_the_devices_own() {
    let (everywhere, here) = (Uuid::new_v4(), Uuid::new_v4());
    let blocks = Blocks::default();
    for block in [everywhere, here] {
        (blocks.0.borrow_mut()).insert(block, DisplaySettings::default());
    }
    let mut held = HeldSettings::<DisplaySettings>::over(blocks.clone());
    held.set_layers(Layers {
        every_device: Some(everywhere),
        this_device: None,
    });
    held.sync();
    assert!(!held.lacks_this_device());

    let from = displays(&DisplaySettings::default());
    let mut to = from.clone();
    to.change(MONITOR, |display| display.mode = Some(SMALL));
    change_displays(
        &mut held,
        &DisplayChange {
            from,
            to,
            fallen_back: vec![MONITOR.to_owned()],
        },
    );
    held.sync();
    let mode = |held: &HeldSettings<DisplaySettings>| {
        held.read().and_then(|read| read.layered().mode(MONITOR))
    };
    assert_eq!(mode(&held), Some(SMALL), "it holds at once");
    assert!(held.lacks_this_device());

    held.set_layers(Layers {
        every_device: Some(everywhere),
        this_device: Some(here),
    });
    held.sync();
    assert!(!held.lacks_this_device());
    assert_eq!(mode(&held), Some(SMALL));
    let blocks = blocks.0.borrow();
    assert_eq!(blocks[&everywhere].mode(MONITOR), None);
    assert_eq!(blocks[&here].mode(MONITOR), Some(SMALL));
}
