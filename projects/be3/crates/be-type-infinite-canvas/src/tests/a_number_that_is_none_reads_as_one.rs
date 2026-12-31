use super::*;

use crate::{CanvasArea, Entity, PathPoint, PenStep};
use be_block_model::{List, ObjectId, Placed};

/// Another build, or a damaged one, may store anything: what is read of it can be drawn.
#[test]
fn a_number_that_is_none_reads_as_one() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX];
    for (shape, bad) in [
        CanvasShape::Rectangle,
        CanvasShape::Path,
        CanvasShape::Freehand,
    ]
    .into_iter()
    .flat_map(|shape| bad.map(|bad| (shape, bad)))
    {
        let odd = CanvasPoint::new(1.0, bad);
        let point = PathPoint {
            at: odd,
            handle_in: Some(odd),
            handle_out: None,
        };
        let far = PenStep {
            x: i32::MAX,
            y: i32::MIN,
            pressure: i16::MAX,
        };
        let id = Uuid::new_v4();
        let entity = Entity {
            shape: Some(shape),
            position: Placed(odd),
            rotation: Placed(bad),
            area: CanvasArea {
                min: odd,
                size: odd,
            },
            path: [point.clone(), point].into_iter().collect(),
            stroke: vec![far; 3].into(),
            stroke_width: bad,
            opacity: bad,
            line_height: if bad.is_nan() { 0.0 } else { bad },
            ..Entity::default()
        };
        let content = CanvasContent::new(&Canvas {
            entities: List::with_ids([(ObjectId::from_uuid(id), entity)]),
            ..Canvas::default()
        });
        let shown = found(&content, id);
        let transform = shown.transform();
        let numbers = [
            transform.center.x,
            transform.center.y,
            transform.size.x,
            transform.size.y,
            transform.rotation,
            shown.style.stroke_width,
            shown.style.opacity,
            shown.text_style.line_height,
        ];
        assert!(shown.text_style.line_height > 0.0);
        let edges = shown.edges().into_iter().flat_map(|at| [at.x, at.y]);
        assert!(
            numbers.into_iter().chain(edges).all(f32::is_finite),
            "{shape:?} {bad}: {shown:?}"
        );
        assert_eq!(
            CanvasReader::new(&content).outline(id).unwrap().transform(),
            transform
        );
    }
}
