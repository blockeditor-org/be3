use super::*;
use crate::{MAX_RASTER_PALETTE_COLORS, default_raster_palette};

#[test]
fn of_two_colours_put_into_the_palette_at_once_both_stay() {
    let content = CanvasContent::new(&Canvas::with_entities([]));
    let color = |red| CanvasPixel::new(red, 1, 2, 255);
    let add = |red| InfiniteCanvasOperation::AddColor { color: color(red) };
    let remove = |color| InfiniteCanvasOperation::RemoveColor { color };
    let usual = default_raster_palette();
    assert_eq!(Canvas::palette_in(&content), usual);

    let at_once = |content: &CanvasContent, operations: &[InfiniteCanvasOperation]| {
        let edits = operations.iter().map(|made| Canvas::edit_in(content, made));
        let mut together = content.clone();
        for edit in edits.collect::<Vec<_>>() {
            together.apply(&edit);
        }
        together
    };
    let both = at_once(&content, &[add(1), add(2), add(1)]);
    let all = [usual.clone(), vec![color(1), color(2)]].concat();
    assert_eq!(Canvas::palette_in(&both), all);
    let less = at_once(&content, &[add(1), remove(usual[3])]);
    let mut left = [usual.clone(), vec![color(1)]].concat();
    left.remove(3);
    assert_eq!(Canvas::palette_in(&less), left);

    let two = CanvasContent::new(&Canvas {
        palette: Default::default(),
        ..Canvas::with_entities([])
    });
    let two = canvas_run(&canvas_run(&two, add(1)), add(2));
    let none = at_once(&two, &[remove(color(1)), remove(color(2))]);
    assert_eq!(Canvas::palette_in(&none), [], "the last two, each by one");

    let mut few = canvas_run(&both, remove(color(1)));
    few = canvas_run(&few, add(1));
    assert_eq!(Canvas::palette_in(&few).last(), Some(&color(1)), "again");
    for held in Canvas::palette_in(&few) {
        few = canvas_run(&few, remove(held));
    }
    assert_eq!(Canvas::palette_in(&few), [], "and none is one too");
    for red in 0..40 {
        few = canvas_run(&few, add(red));
    }
    assert_eq!(Canvas::palette_in(&few).len(), MAX_RASTER_PALETTE_COLORS);
}
