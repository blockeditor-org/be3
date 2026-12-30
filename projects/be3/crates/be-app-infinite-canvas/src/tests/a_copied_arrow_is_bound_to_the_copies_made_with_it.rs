use super::*;
use be_type_infinite_canvas::CanvasBinding;

use crate::geometry::{Rasters, duplicate_entities};

/// An arrow copied with one of the two shapes it joins is bound to the copy of that one, and to
/// nothing at its other end. The original is as it was.
#[test]
fn a_copied_arrow_is_bound_to_the_copies_made_with_it() {
    let from = placed(1, CanvasShape::Rectangle, CanvasPoint::new(-200.0, 0.0));
    let to = placed(2, CanvasShape::Rectangle, CanvasPoint::new(200.0, 0.0));
    let mut arrow = path(
        Uuid::from_u128(3),
        &[CanvasPoint::new(-140.0, 0.0), CanvasPoint::new(140.0, 0.0)],
    );
    let bound = |entity| {
        Some(CanvasBinding {
            entity,
            anchor: CanvasPoint::default(),
        })
    };
    arrow.bindings = [bound(from.id), bound(to.id)];

    let offset = CanvasPoint::new(24.0, 24.0);
    let (copies, _) = duplicate_entities(vec![arrow.clone(), to], offset, &Rasters::new());
    let [copy, end] = &copies[..] else {
        panic!("two were copied");
    };
    assert_eq!(copy.bindings, [None, bound(end.id)]);
    let points = |entity: &CanvasEntity| entity.points().iter().map(|at| at.id).collect::<Vec<_>>();
    assert!(!points(copy).iter().any(|id| points(&arrow).contains(id)));
    let moved = |entity: &CanvasEntity| entity.world_points()[1].at();
    assert_eq!(moved(copy).x, moved(&arrow).x + 24.0);
}
