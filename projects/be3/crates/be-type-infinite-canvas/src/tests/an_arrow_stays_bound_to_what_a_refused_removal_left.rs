use super::*;

use crate::CanvasBinding;

#[test]
fn an_arrow_stays_bound_to_what_a_refused_removal_left() {
    let (content, ids) = squares(3);
    let (content, group) = grouped(&content, &ids[..2]);
    let mut arrow = CanvasEntity::path(&[CanvasPoint::new(0.0, 100.0), CanvasPoint::default()]);
    arrow.bindings[1] = Some(CanvasBinding {
        entity: ids[0],
        anchor: CanvasPoint::default(),
    });
    let base = canvas_run(
        &content,
        InfiniteCanvasOperation::Add {
            entity: Box::new(arrow.clone()),
            pixels: None,
        },
    );
    let remove = InfiniteCanvasOperation::Remove { ids: vec![group] };
    let remove = Canvas::edit_in(&base, &remove);
    let put = InfiniteCanvasOperation::Place {
        ids: vec![ids[2]],
        holder: Some(group),
        below: None,
    };
    let kept = edited(&base, [Canvas::edit_in(&base, &put), remove.clone()]);
    let end = |content: &CanvasContent| found(content, arrow.id).world_points()[1].at();
    let before = end(&base);
    assert_eq!(end(&kept), before);

    let moved = edited(&kept, [moving(&kept, group, 1000.0, 0.0)]);
    assert!(end(&moved).x > 900.0, "it follows what stayed");
    let gone = edited(&base, [remove]);
    assert_eq!(end(&gone), before, "it ends where it did, bound to nothing");
}
