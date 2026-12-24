use be_lib_ui_types::{Key, Modifiers};

use super::*;
use crate::PALETTE_LAYER;

/// No frame shows the palette's layer empty: closing, it goes with the frame it closes in.
#[test]
fn the_palette_is_gone_from_the_frame_that_takes_in_the_escape_closing_it() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);
    let palette = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    let shows = |done: &FrameDone| layer_of(done, PALETTE_LAYER).is_some();
    let _ = until(
        &mut root,
        &mut time,
        chord(Key::P, palette),
        "the palette shows",
        shows,
    );
    root.input(
        None,
        1.0,
        be_lib_ui_types::input::encode(&chord(Key::Escape, Modifiers::NONE)),
    )
    .expect("the root takes input");
    time += 1;
    assert!(!shows(&step(&mut root, time)));
}
