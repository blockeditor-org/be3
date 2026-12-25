use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Rect, pos2};
use be_type_example_counter::CounterContent;

/// Zoomed far out, a board of notes would start as many previews as it holds.
#[test]
fn a_block_a_few_pixels_wide_is_shown_as_its_card() {
    let counter = Uuid::new_v4();
    let mut embedded = entity(Uuid::from_u128(1));
    embedded.shape = CanvasShape::Editor;
    embedded.block = Some(counter);
    embedded.transform =
        CanvasTransform::new(CanvasPoint::default(), CanvasPoint::new(200.0, 160.0), 0.0);
    let block_type = CounterContent::CONTENT_TYPE;
    let known = [BlockInfo::new(counter, block_type, BlockParent::Root)];
    let mut editor = open(&Canvas::with_entities([embedded]), false, &known);
    let size = editor.rect().size();
    let mut zoom = |scale: f32| {
        let center = pos2(size.x / 2.0, size.y / 2.0);
        editor.set_view(Rect::from_center_size(center, size * scale), scale);
        editor.run();
        editor.settle();
        editor.children().len()
    };
    assert_eq!(zoom(1.0), 1);
    assert_eq!(zoom(0.05), 0, "ten pixels wide");
    assert_eq!(zoom(0.11), 0, "still too small to show again");
    assert_eq!(zoom(0.2), 1);
    assert_eq!(zoom(0.11), 1, "kept a little smaller than it is shown at");
    assert_eq!(zoom(0.05), 0);
}
