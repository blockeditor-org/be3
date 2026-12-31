use super::picture::*;
use super::*;

/// Only the textures of its layers go with a menu whose rows took them, and a menu whose rows take
/// none has none to go.
#[test]
fn a_group_that_comes_and_goes_keeps_the_renderer_that_drew_it() {
    for covered in [false, true] {
        let mut picture = Picture::new();
        picture.background = Color32::TRANSPARENT;
        let mut layered = 0;
        a_sheet_rising_and_leaving(covered, |output, _| {
            picture.draw(output);
            layered += usize::from(picture.renderer.layered);
        });
        assert_eq!(layered > 0, covered);
        assert!(!picture.renderer.layered, "the sheet has gone");
        let made = picture.renderer.resources().0.borrow().made;
        assert_eq!(
            made, 2,
            "one that draws what changed, and one that draws it whole"
        );
    }
}
