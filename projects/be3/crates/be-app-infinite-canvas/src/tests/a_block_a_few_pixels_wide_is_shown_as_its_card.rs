use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Rect, pos2};
use be_type_example_counter::CounterContent;

/// A canvas of a counter at each of `at`, and how many of them it embeds once it is seen at a
/// scale.
fn counters(at: &[CanvasPoint]) -> impl FnMut(f32) -> usize + use<> {
    let block_type = CounterContent::CONTENT_TYPE;
    let (entities, known): (Vec<CanvasEntity>, Vec<BlockInfo>) = at
        .iter()
        .zip(1..)
        .map(|(at, id)| {
            let mut embedded = entity(Uuid::from_u128(id));
            embedded.shape = CanvasShape::Editor;
            let block = Uuid::from_u128(1_000 + id);
            embedded.block = Some(block);
            embedded.set_transform(CanvasTransform::new(
                *at,
                CanvasPoint::new(200.0, 160.0),
                0.0,
            ));
            (
                embedded,
                BlockInfo::new(block, block_type, BlockParent::Root),
            )
        })
        .unzip();
    let mut editor = open(&Canvas::with_entities(entities), false, &known);
    let size = editor.rect().size();
    move |scale: f32| {
        let center = pos2(size.x / 2.0, size.y / 2.0);
        editor.set_view(Rect::from_center_size(center, size * scale), scale);
        editor.run();
        editor.settle();
        editor.children().len()
    }
}

/// Zoomed far out, a board of notes would start as many previews as it holds.
#[test]
fn a_block_a_few_pixels_wide_is_shown_as_its_card() {
    let mut seen_at = counters(&[CanvasPoint::new(1_500.0, 0.0)]);
    assert_eq!(seen_at(0.05), 0, "ten pixels wide");
    assert_eq!(seen_at(0.11), 0, "still too small to show");
    assert_eq!(seen_at(0.2), 1);
    assert_eq!(seen_at(0.05), 1, "one of few, which would start again");

    let many: Vec<CanvasPoint> = (0..40)
        .map(|index| {
            let (column, row) = ((index % 8) as f32, (index / 8) as f32);
            CanvasPoint::new((column - 3.5) * 220.0, (row - 2.0) * 180.0)
        })
        .collect();
    let mut seen_at = counters(&many);
    assert_eq!(seen_at(0.3), 40);
    assert_eq!(seen_at(0.11), 40, "a little smaller starts none again");
    assert_eq!(seen_at(0.08), 0, "more than are kept");
    assert_eq!(seen_at(0.11), 0, "and too small to start");
}
