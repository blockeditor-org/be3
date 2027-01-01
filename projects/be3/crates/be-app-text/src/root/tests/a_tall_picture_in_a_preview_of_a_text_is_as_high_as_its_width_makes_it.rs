use super::*;

/// A preview is a picture of the text, with no page to see it in.
#[test]
fn a_tall_picture_in_a_preview_of_a_text_is_as_high_as_its_width_makes_it() {
    let (host, text) = tall_ones();
    let mut preview =
        BeuiTest::<TextRoot>::preview(open(&host, BLOCK_ID)).with_size(Vec2::new(400.0, 300.0));
    preview.hold(None, TextBlock::of(&text));
    preview.run();
    let tall = place(&preview, 0);
    assert_eq!(tall.width(), 400.0);
    assert!((tall.height() - 400.0 / 0.375).abs() < 2.0, "{tall:?}");
}
