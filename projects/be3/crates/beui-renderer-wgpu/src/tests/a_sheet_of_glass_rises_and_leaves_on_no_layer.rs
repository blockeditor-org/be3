use super::picture::*;
use super::*;

/// A menu's sheet on a phone, whose disabled rows show less: a layer is drawn in two more passes of
/// each frame it is up. It is cut out of its scrim, on the surface it has to itself, and is what the
/// frame drawn whole is.
#[test]
fn a_sheet_of_glass_rises_and_leaves_on_no_layer() {
    let mut picture = Picture::new();
    picture.background = Color32::TRANSPARENT;
    a_sheet_rising_and_leaving(false, |output, frame| {
        let taken = layers(|| {
            picture.draw(output);
        });
        assert_eq!(taken, 0, "{frame}");
        if let Some(differing) = differing(&picture.read(), &[]) {
            panic!("{frame}: {differing}");
        }
    });
}
