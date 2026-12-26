use be_block::display_settings::Rotation;

use super::*;

#[test]
fn each_display_is_configured_at_the_scale_chosen_for_it() {
    let everywhere = edited(DisplaySettings::default(), |own| {
        own.set_screen_scale(MONITOR, Some(150))
    });
    let everywhere = edited(everywhere, |own| own.set_screen_scale(LAPTOP, Some(175)));
    let here = edited(DisplaySettings::default(), |own| {
        own.set_screen_scale(LAPTOP, Some(225))
    });
    let here = edited(here, |own| {
        own.set_rotation(PROJECTOR, Some(Rotation::Clockwise90))
    });

    let config = displays(&here.over(&everywhere));
    assert_eq!(
        config.display(LAPTOP).scale,
        Some(2.25),
        "this device's wins"
    );
    assert_eq!(config.display(MONITOR).scale, Some(1.5));
    assert_eq!(
        config.display(PROJECTOR),
        DisplaySetup {
            id: PROJECTOR.to_owned(),
            rotation: Rotation::Clockwise90,
            ..DisplaySetup::default()
        },
        "a display with no scale chosen is left to its default"
    );
}
