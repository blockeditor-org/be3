use crate::{CanvasTouch, MainPointer, Motion, PreferenceLayer, Preferences, TextScale, ThemeKind};

#[test]
fn a_layer_takes_what_it_leaves_unset_from_the_layer_below() {
    let system = PreferenceLayer {
        theme: Some(ThemeKind::Light),
        motion: Some(Motion::Instant),
        canvas_touch: None,
        system_text: Some(TextScale::new(1.3)),
        pointer: Some(MainPointer::Fine),
        chosen_text: None,
    };
    let app = PreferenceLayer {
        theme: Some(ThemeKind::EPaper),
        motion: None,
        canvas_touch: Some(CanvasTouch::Off),
        system_text: None,
        pointer: None,
        chosen_text: None,
    };
    assert_eq!(
        app.over(system).resolve(),
        Preferences {
            theme: ThemeKind::EPaper,
            motion: Motion::Instant,
            canvas_touch: CanvasTouch::Off,
            text_scale: TextScale::new(1.3),
            pointer: MainPointer::Fine,
        }
    );
    assert_eq!(PreferenceLayer::EMPTY.resolve(), Preferences::default());
}
