use super::*;
use be_sdk_beui::{Key, Modifiers};

#[test]
fn a_colour_put_into_the_palette_and_taken_out_shows_so() {
    let mut editor = raster_editor(&[]);
    let swatches = |editor: &BeuiTest<CanvasRoot>| {
        (0..)
            .take_while(|at| editor.shown(&format!("infinite-canvas.raster.swatch.{at}")))
            .count()
    };
    let usual = swatches(&editor);
    editor.click("infinite-canvas.raster.hex");
    editor.key(Key::A, Modifiers::CTRL);
    editor.type_text("#01020304");
    editor.click("infinite-canvas.raster.palette-add");
    assert_eq!(swatches(&editor), usual + 1);
    editor.click("infinite-canvas.raster.palette-remove");
    assert_eq!(swatches(&editor), usual);
    undo(&mut editor);
    assert_eq!(swatches(&editor), usual + 1);
    undo(&mut editor);
    assert_eq!(swatches(&editor), usual);
}
