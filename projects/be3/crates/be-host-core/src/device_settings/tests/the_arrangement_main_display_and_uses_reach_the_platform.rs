use super::*;

#[test]
fn the_arrangement_main_display_and_uses_reach_the_platform() {
    let settings = edited(DisplaySettings::default(), |own| {
        own.set_used(PROJECTOR, Some(DisplayUse::Mirror(LAPTOP.to_owned())))
    });
    let settings = edited(settings, |own| own.set_used(MONITOR, Some(DisplayUse::Off)));
    let settings = edited(settings, |_| {
        DisplaySettings::set_arrangement(Some(Arrangement {
            main: Some(LAPTOP.to_owned()),
            places: vec![ScreenPlace {
                id: LAPTOP.to_owned(),
                x: 2560,
                y: 640,
            }],
        }))
    });

    let config = displays(&settings);
    assert_eq!(config.display(MONITOR).used, DisplayUse::Off);
    assert_eq!(
        config.display(PROJECTOR).used,
        DisplayUse::Mirror(LAPTOP.to_owned())
    );
    assert_eq!(config.main.as_deref(), Some(LAPTOP));
    assert_eq!(config.display(LAPTOP).position, Some(pos2(2560.0, 640.0)));
}
