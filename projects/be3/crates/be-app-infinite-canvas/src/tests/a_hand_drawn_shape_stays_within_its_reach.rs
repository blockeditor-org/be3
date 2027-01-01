use super::*;
use crate::root::paint::drawn_bounds;
use crate::root::sketch::{Mark, Sketch};
use be_sdk_beui::beui::{Path, PathElement, Pos2, Rect, pos2};
use be_type_infinite_canvas::{CanvasFill, CanvasLook};

/// The box a path's lines and curves pass through, not that of their control points.
fn traced(path: &Path) -> Rect {
    let mut from = Pos2::ZERO;
    let mut bounds = Rect::NOTHING;
    for element in path.elements() {
        let (first, second, to) = match *element {
            PathElement::MoveTo(to) => (to, to, to),
            PathElement::LineTo(to) => (from, to, to),
            PathElement::CubicTo(first, second, to) => (first, second, to),
            PathElement::QuadTo(..) => unreachable!("a sketch draws no quadratic curve"),
            PathElement::Close => continue,
        };
        if !matches!(element, PathElement::MoveTo(_)) {
            for step in 0..=16 {
                let t = step as f32 / 16.0;
                let u = 1.0 - t;
                let mix = |a: f32, b: f32, c: f32, d: f32| {
                    u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                };
                let at = pos2(
                    mix(from.x, first.x, second.x, to.x),
                    mix(from.y, first.y, second.y, to.y),
                );
                bounds = bounds.union(Rect::from_min_max(at, at));
            }
        }
        from = to;
    }
    bounds
}

/// A preview, a thumbnail and an export of a hand-drawn shape cover all it draws, whatever its
/// size, seed and roughness, with little room to spare: a long side strays by its bow alone.
#[test]
fn a_hand_drawn_shape_stays_within_its_reach() {
    for shape in [
        CanvasShape::Rectangle,
        CanvasShape::Diamond,
        CanvasShape::Ellipse,
    ] {
        for size in [30.0, 190.0, 480.0, 1000.0, 4000.0] {
            for roughness in [0.5, 1.0, 2.0] {
                for seed in 0..40 {
                    let mut entity = shaped(Uuid::from_u128(1), shape);
                    entity.set_transform(CanvasTransform::new(
                        CanvasPoint::new(0.0, 0.0),
                        CanvasPoint::new(size, size * 0.6),
                        seed as f32 * 0.1,
                    ));
                    entity.style.look = CanvasLook::HandDrawn;
                    entity.style.fill = CanvasFill::Hatched;
                    entity.style.roughness = roughness;
                    entity.style.seed = seed;
                    let drawn = drawn_bounds(&entity)
                        .expanded(-entity.style.stroke_width * 0.5 + 0.01)
                        .rect();
                    for part in &Sketch::of(&entity, false).parts {
                        let (Mark::Fill(path) | Mark::Stroke(path, _)) = &part.mark else {
                            unreachable!("only a stroke in progress is painted ahead");
                        };
                        let traced = traced(path);
                        assert!(
                            drawn.contains_rect(traced),
                            "a {shape:?} {size} wide at {roughness} with seed {seed} draws {traced:?}, past {drawn:?}"
                        );
                    }
                }
            }
        }
    }
    let mut wide = shaped(Uuid::from_u128(1), CanvasShape::Rectangle);
    wide.set_transform(CanvasTransform::new(
        CanvasPoint::new(500.0, 50.0),
        CanvasPoint::new(1000.0, 100.0),
        0.0,
    ));
    wide.style.look = CanvasLook::HandDrawn;
    wide.style.roughness = 1.0;
    assert!(drawn_bounds(&wide).min.x > -7.0);
}
