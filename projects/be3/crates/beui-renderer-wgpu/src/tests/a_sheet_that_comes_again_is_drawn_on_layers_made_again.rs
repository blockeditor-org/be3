use super::picture::*;
use super::*;

/// The textures of a sheet's layers go when it has gone, and the sheet's next coming makes others,
/// on the same renderer. Each frame of both is what it is drawn whole by one that has only just begun.
#[test]
fn a_sheet_that_comes_again_is_drawn_on_layers_made_again() {
    let mut picture = Picture::new();
    picture.background = Color32::TRANSPARENT;
    let mut comings = 0;
    let mut held = false;
    a_sheet_rising_and_leaving(true, |output, frame| {
        picture.whole = Renderer::new(picture.renderer.resources());
        picture.draw(output);
        let holds = picture.renderer.layered;
        comings += usize::from(holds && !held);
        held = holds;
        if let Some(differing) = differing(&picture.read(), &[]) {
            panic!("{frame}: {differing}");
        }
    });
    assert_eq!(comings, 2, "its layers were made again");
    assert!(!held, "and went again");
}
