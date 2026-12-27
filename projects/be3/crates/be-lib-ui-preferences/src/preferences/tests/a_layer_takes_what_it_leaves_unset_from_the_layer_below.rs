use crate::{CanvasTouch, MainPointer, Motion, PreferenceLayer, Preferences, TextScale, ThemeKind};

#[test]
fn a_layer_takes_what_it_leaves_unset_from_the_layer_below() {
    let system = PreferenceLayer {
        theme: Some(ThemeKind::Light),
        motion: Some(Motion::Instant),
        canvas_touch: None,
        text_scale: Some(TextScale::new(1.3)),
        pointer: Some(MainPointer::Coarse),
    };
    let app = PreferenceLayer {
        theme: Some(ThemeKind::EPaper),
        motion: None,
        canvas_touch: Some(CanvasTouch::Off),
        text_scale: None,
        pointer: None,
    };
    assert_eq!(
        app.over(system).resolve(),
        Preferences {
            theme: ThemeKind::EPaper,
            motion: Motion::Instant,
            canvas_touch: CanvasTouch::Off,
            text_scale: TextScale::new(1.3),
            pointer: MainPointer::Coarse,
        }
    );
    assert_eq!(PreferenceLayer::EMPTY.resolve(), Preferences::default());
}
