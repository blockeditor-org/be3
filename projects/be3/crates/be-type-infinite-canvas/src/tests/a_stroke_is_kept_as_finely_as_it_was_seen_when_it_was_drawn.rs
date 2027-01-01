use super::*;

use crate::CanvasSample;

/// Also one that goes on as it is drawn, however far, and it is the same as if drawn at once. A
/// million units off, the numbers of the canvas themselves are coarser than what is seen.
#[test]
fn a_stroke_is_kept_as_finely_as_it_was_seen_when_it_was_drawn() {
    let from = CanvasPoint::new(700.0, -300.0);
    let far = CanvasPoint::new(1.0e6, -1.0e6);
    // The last goes on for more steps than an `f32` can count.
    let drawn = [
        (0.1, from, 1.37),
        (1.0, from, 1.37),
        (1.3, from, 1.37),
        (64.0, from, 1.37),
        (1.0, far, 1.37),
        (1.0, from, 3001.0),
    ];
    for (zoom, from, stride) in drawn {
        let samples: Vec<CanvasSample> = (0..400_u16)
            .map(|step| {
                let along = f32::from(step);
                let at = CanvasPoint::new(along * stride, (along * 0.3).sin() * 40.0 + along * 9.1);
                let at = CanvasPoint::new(from.x + at.x / zoom, from.y + at.y / zoom);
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
            let off = (kept.x - sample.x).hypot(kept.y - sample.y);
            let reach = sample.x.abs().max(sample.y.abs());
            let coarse = match reach > 1.0e5 {
                true => reach * f32::EPSILON * 1.5,
                false => 0.0,
            };
            let most = 1.0 / 32.0 / zoom + coarse;
            assert!(off <= most, "at {zoom}, {sample:?} is {off} off");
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
