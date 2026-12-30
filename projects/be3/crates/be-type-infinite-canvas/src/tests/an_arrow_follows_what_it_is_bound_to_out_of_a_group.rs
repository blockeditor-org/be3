use super::*;

use crate::{BINDING_GAP, CanvasBinding};

/// An arrow's end is worked out through what holds the arrow and what holds its target.
#[test]
fn an_arrow_follows_what_it_is_bound_to_out_of_a_group() {
    let (content, ids) = squares(3);
    let mut arrow = CanvasEntity::path(&[CanvasPoint::new(0.0, 50.0), CanvasPoint::new(0.0, 0.0)]);
    arrow.bindings[1] = Some(CanvasBinding {
        entity: ids[0],
        anchor: CanvasPoint::default(),
    });
    let id = arrow.id;
    let add = InfiniteCanvasOperation::Add {
        entity: Box::new(arrow),
        pixels: None,
    };
    let content = canvas_run(&content, add);
    let (content, target) = grouped(&content, &ids[..2]);
    let (content, holder) = grouped(&content, &[id, ids[2]]);
    let ends = |content: &CanvasContent| {
        let points = found(content, id).world_points();
        [0, 1].map(|end| (points[end].at().x, points[end].at().y.round()))
    };
    let gap = 5.0 + BINDING_GAP;
    let expected = [(0.0, 50.0), (0.0, gap)];
    assert_eq!(ends(&content), expected);

    let away = edited(&content, [moving(&content, target, 0.0, 100.0)]);
    let expected = [(0.0, 50.0), (0.0, 100.0 - gap)];
    assert_eq!(ends(&away), expected);

    let along = edited(&content, [moving(&content, holder, 0.0, 100.0)]);
    let expected = [(0.0, 150.0), (0.0, gap)];
    assert_eq!(ends(&along), expected);

    // Gone with its group, the target leaves the end where it showed.
    let left = canvas_run(
        &along,
        InfiniteCanvasOperation::Remove { ids: vec![target] },
    );
    assert_eq!(ends(&left), expected);
    assert_eq!(found(&left, id).bindings, [None, None]);
}
