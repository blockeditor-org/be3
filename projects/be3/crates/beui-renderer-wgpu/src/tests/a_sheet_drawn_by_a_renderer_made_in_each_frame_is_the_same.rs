use super::picture::*;
use super::*;

/// Vello's renderer for a surface is made in the first frame it draws, and its layers' textures in
/// the first with a layer: as a menu comes in, say. Nothing of a sheet whose rows take layers shows
/// that they were, in any frame it moves in.
#[test]
fn a_sheet_drawn_by_a_renderer_made_in_each_frame_is_the_same() {
    let mut picture = Picture::new();
    picture.background = Color32::TRANSPARENT;
    let mut taken = 0;
    a_sheet_rising_and_leaving(true, |output, frame| {
        if let Some(vello) = &mut picture.renderer.vello {
            vello.renderer = None;
        }
        taken += layers(|| {
            picture.draw(output);
        });
        if let Some(differing) = differing(&picture.read(), &[]) {
            panic!("{frame}: {differing}");
        }
    });
    assert!(taken > 0, "its rows are drawn on layers");
}
