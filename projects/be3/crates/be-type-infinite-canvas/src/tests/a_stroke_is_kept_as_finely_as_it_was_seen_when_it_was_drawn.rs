use super::*;

use crate::CanvasSample;

/// Also one that goes on as it is drawn, however far, and it is the same as if drawn at once.
#[test]
fn a_stroke_is_kept_as_finely_as_it_was_seen_when_it_was_drawn() {
    for zoom in [0.1, 1.0, 1.3, 64.0] {
        let samples: Vec<CanvasSample> = (0..400_u16)
            .map(|step| {
                let along = f32::from(step);
                let at = CanvasPoint::new(along * 1.37, (along * 0.3).sin() * 40.0 + along * 9.1);
                let at = CanvasPoint::new(700.0 + at.x / zoom, -300.0 + at.y / zoom);
                CanvasSample::new(at, 0.5 + (along * 0.1).cos() * 0.5)
            })
            .collect();
        let started = CanvasEntity::pen(&samples[..2], zoom);
        let id = started.id;
        let base = canvas_run(
            &CanvasContent::default(),
            InfiniteCanvasOperation::Add {
                entity: Box::new(started),
                pixels: None,
            },
        );
        let drawn = samples[2..].chunks(7).fold(base, |content, samples| {
            let samples = samples.to_vec();
            canvas_run(&content, InfiniteCanvasOperation::Extend { id, samples })
        });

        let stroke = found(&drawn, id);
        for (kept, sample) in stroke.world_stroke().iter().zip(&samples) {
            let off = (kept.x - sample.x).hypot(kept.y - sample.y) * zoom;
            assert!(off <= 1.0 / 32.0, "at {zoom}, {off} of a point off");
            assert!((kept.pressure - sample.pressure).abs() <= 1.0 / 255.0);
        }
        let mut at_once = CanvasEntity::pen(&samples, zoom).with_id(id);
        at_once.style = stroke.style;
        assert_eq!(stroke.stroke(), at_once.stroke());
        let entities = vec![at_once];
        let again = Canvas::edit_in(&drawn, &InfiniteCanvasOperation::Update { entities });
        assert_eq!(again.0.len(), 0);
    }
}
