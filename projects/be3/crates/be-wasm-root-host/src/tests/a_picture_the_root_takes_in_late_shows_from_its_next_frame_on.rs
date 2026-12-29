use be_lib_ui_types::Modifiers;
use be_wasm_painter_testing::SURFACE;

use super::*;

/// As a recording has it (`drive present late`), the root lays out for a picture with the frame
/// after the one it came in, and the picture shows from that one on too.
#[test]
fn a_picture_the_root_takes_in_late_shows_from_its_next_frame_on() {
    let mut root = root();
    let late = |root: &mut Root, time: u64| {
        root.frame(
            FrameRequest {
                presents_late: true,
                ..request(time)
            },
            Instant::now() + PATIENT,
        )
        .expect("the root draws")
    };
    late(&mut root, 1);
    press_key(&mut root, PAINTS, Modifiers::NONE);
    let done = late(&mut root, 2);
    let painter = layer_of(&done, PAINTER_LAYER).expect("the painter answered");
    let Surface::Screen { instance, .. } = painter.surface else {
        panic!("the painter's layer shows a screen");
    };
    assert!(root.surface(instance, SURFACE).is_none(), "it is late");
    late(&mut root, 3);
    assert!(root.surface(instance, SURFACE).is_some());
}
