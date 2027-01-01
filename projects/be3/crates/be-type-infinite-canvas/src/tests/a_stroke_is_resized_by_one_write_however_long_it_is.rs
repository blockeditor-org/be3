use super::*;

use crate::CanvasSample;

/// Nor is what a peer draws on meanwhile lost, or anywhere but under their pen.
#[test]
fn a_stroke_is_resized_by_one_write_however_long_it_is() {
    let at = |x: f32, y: f32| CanvasSample::new(CanvasPoint::new(x, y), 0.5);
    let samples: Vec<CanvasSample> = (0..1000)
        .map(|step| at(100.0 + step as f32 * 0.1, (step % 7) as f32))
        .collect();
    let stroke = CanvasEntity::pen(&samples, 1.0);
    let base = canvas_run(
        &CanvasContent::default(),
        InfiniteCanvasOperation::Add {
            entity: Box::new(stroke.clone()),
            pixels: None,
        },
    );
    let mut resized = stroke.clone();
    let size = CanvasPoint::new(199.8, 3.0);
    resized.set_transform(CanvasTransform::new(
        CanvasPoint::new(199.9, 1.5),
        size,
        0.0,
    ));
    let entities = vec![resized];
    let resize = Canvas::edit_in(&base, &InfiniteCanvasOperation::Update { entities });
    assert_eq!(resize.0.len(), 1);

    let resized = edited(&base, [resize]);
    let ends = |content: &CanvasContent| {
        let stroke = found(content, stroke.id).world_stroke();
        [stroke[0], stroke[stroke.len() - 1]].map(|at| (at.x.round(), at.y.round()))
    };
    assert_eq!(ends(&resized), [(100.0, 0.0), (300.0, 3.0)]);
    let extended = canvas_run(
        &resized,
        InfiniteCanvasOperation::Extend {
            id: stroke.id,
            samples: vec![at(400.0, -50.0)],
        },
    );
    assert_eq!(ends(&extended), [(100.0, 0.0), (400.0, -50.0)]);
}
