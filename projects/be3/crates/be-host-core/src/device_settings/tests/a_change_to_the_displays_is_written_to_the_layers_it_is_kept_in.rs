use be_block::display_settings::{DisplayMode, Rotation};

use super::*;

const FAST: DisplayMode = DisplayMode {
    width: 2560,
    height: 1440,
    refresh_millihertz: 143_998,
};
const SLOW: DisplayMode = DisplayMode {
    width: 2560,
    height: 1440,
    refresh_millihertz: 59_951,
};

/// A change the platform made writes only what it changed, each setting to its own layer: a
/// mode to every device's, unless the display fell back to it here, and what the display is
/// used for to this device's. A rotation the layer inherits stays out of it.
#[test]
fn a_change_to_the_displays_is_written_to_the_layers_it_is_kept_in() {
    let (everywhere, here) = (Uuid::new_v4(), Uuid::new_v4());
    let turned = edited(DisplaySettings::default(), |own| {
        own.set_rotation(MONITOR, Some(Rotation::Clockwise90))
    });
    let blocks = Blocks::default();
    blocks.0.borrow_mut().insert(everywhere, turned.clone());
    blocks
        .0
        .borrow_mut()
        .insert(here, DisplaySettings::default());
    let mut held = HeldSettings::<DisplaySettings>::over(blocks.clone());
    held.set_layers(Layers {
        every_device: Some(everywhere),
        this_device: Some(here),
    });
    assert_eq!(held.sync(), Some(turned.clone()));

    let from = displays(&turned);
    let mut to = from.clone();
    to.change(MONITOR, |display| display.mode = Some(FAST));
    to.change(LAPTOP, |display| {
        display.mode = Some(SLOW);
        display.used = DisplayUse::Off;
    });
    let change = DisplayChange {
        from: from.encode(),
        to: to.encode(),
        fallen_back: vec![LAPTOP.to_owned()],
    };
    change_displays(&mut held, &change).expect("the change is read");

    let blocks = blocks.0.borrow();
    let (everywhere, here) = (&blocks[&everywhere], &blocks[&here]);
    assert_eq!(everywhere.mode(MONITOR), Some(FAST));
    assert_eq!(
        everywhere.mode(LAPTOP),
        None,
        "the other devices keep the mode they chose"
    );
    assert_eq!(here.mode(LAPTOP), Some(SLOW));
    assert_eq!(here.used(LAPTOP), DisplayUse::Off);
    assert_eq!(here.screen(MONITOR).rotation, None);
}
