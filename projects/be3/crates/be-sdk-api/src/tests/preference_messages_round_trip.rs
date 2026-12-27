use super::*;
use be_lib_ui_types::TextScale;

#[test]
fn preference_messages_round_trip() {
    for theme in ThemeKind::ALL {
        for motion in Motion::ALL {
            for canvas_touch in CanvasTouch::ALL {
                let message = Preferences {
                    theme,
                    motion,
                    canvas_touch,
                    text_scale: TextScale::new(1.3),
                    pointer: MainPointer::Coarse,
                };
                round_trips(&message);
            }
        }
    }
}
