use super::*;

#[test]
fn keeping_a_mode_leaves_a_lower_layers_rotation_alone() {
    let turned = edited(
        &DisplaySettings::default(),
        &[DisplaySettings::default().set_rotation(MONITOR, Some(Rotation::Clockwise270))],
    );
    let mut guard = showing(gaming_monitor(), turned);
    assert!(guard.asking());

    let changes = guard.keep();
    let layers = LayerContents {
        every_device: Some(DisplaySettings::default()),
        this_device: None,
    };
    let kept = written(Landing::new(Some(layers), Default::default()), &changes).into_iter().fold(
        DisplaySettings::default(),
        |own, (layer, write)| {
            assert_eq!(layer, SettingsLayer::EveryDevice);
            edited(&own, &[write.edit_over(&own).expect("the write is made")])
        },
    );

    assert_eq!(kept.mode(MONITOR), Some(fast()));
    assert_eq!(
        kept.screen(MONITOR).rotation,
        None,
        "the layer written is not handed the rotation it inherits"
    );
    assert_eq!(guard.applied().rotation(MONITOR), Rotation::Clockwise270);
    assert_eq!(guard.applied().mode(MONITOR), Some(fast()));
}
