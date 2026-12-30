use super::*;

use crate::CanvasSample;
use be_block_model::{Model, ObjectId};
use be_wasm_schema::Schema;

/// As `Entity`, of a shape this build does not know.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct LaterEntity {
    shape: Option<LaterShape>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum LaterShape {
    Star,
}

/// `content` with `id` of a kind that only a newer build knows.
pub(super) fn later(content: &CanvasContent, id: Uuid) -> CanvasContent {
    let star = LaterEntity::SHAPE.set(ObjectId::from_uuid(id), &Some(LaterShape::Star));
    edited(content, [star.into()])
}

#[test]
fn what_a_newer_build_makes_of_points_or_of_what_it_holds_has_a_box_around_that() {
    let boxed = |content: &CanvasContent, id: Uuid| {
        let shown = found(content, id);
        assert!(shown.is_newer());
        assert_eq!(
            CanvasReader::new(content).outline(id).unwrap().transform(),
            shown.transform()
        );
        let CanvasTransform { center, size, .. } = shown.transform();
        (center.x, center.y, size.x, size.y)
    };

    let (content, ids) = squares(3);
    let (content, inner) = grouped(&content, &ids[..2]);
    let (content, outer) = grouped(&content, &[inner, ids[2]]);
    let content = later(&later(&content, inner), outer);
    assert_eq!(boxed(&content, inner), (10.0, 0.0, 30.0, 10.0));
    assert_eq!(boxed(&content, outer), (20.0, 0.0, 50.0, 10.0));

    let samples =
        [(0.0, 0.0), (30.0, 40.0)].map(|(x, y)| CanvasSample::new(CanvasPoint::new(x, y), 0.5));
    let mut stroke = CanvasEntity::pen(&samples, 1.0);
    stroke.set_size(CanvasPoint::new(60.0, 40.0));
    let id = stroke.id;
    let content = canvas_run(
        &content,
        InfiniteCanvasOperation::Add {
            entity: Box::new(stroke),
            pixels: None,
        },
    );
    assert_eq!(boxed(&later(&content, id), id), (15.0, 20.0, 60.0, 40.0));
}
