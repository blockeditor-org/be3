use super::*;

/// Its handles are said from it, so one person moves a point while another bends the curve there.
#[test]
fn a_curved_point_moves_with_its_handles_by_one_write() {
    let at = |x: f32, y: f32| CanvasPoint::new(x, y);
    let mut curve = CanvasEntity::path(&[at(0.1, 0.0), at(100.3, 0.7)]);
    let bend = |curve: &CanvasEntity, handle: CanvasPoint| {
        let mut curve = curve.clone();
        let mut points = curve.points().to_vec();
        points[1].handle_in = Some(handle);
        curve.set_points(points);
        curve
    };
    curve = bend(&curve, at(-31.7, 0.3));
    let base = canvas_run(
        &CanvasContent::default(),
        InfiniteCanvasOperation::Add {
            entity: Box::new(curve.clone()),
            pixels: None,
        },
    );
    let mut moved = curve.clone();
    let mut points = moved.points().to_vec();
    points[1] = points[1].moved_to(moved.inside(at(77.7, 33.3)));
    moved.set_points(points);
    let [moved, bent] = [moved, bend(&curve, at(-10.0, 20.0))].map(|entity| {
        let entities = vec![entity];
        Canvas::edit_in(&base, &InfiniteCanvasOperation::Update { entities })
    });
    assert_eq!((moved.0.len(), bent.0.len()), (1, 1));

    let held = found(&edited(&base, [moved, bent]), curve.id);
    let end = held.world_points()[1];
    assert_eq!(end.at(), at(77.7, 33.3));
    assert_eq!(end.arrives_from(), at(67.7, 53.3));
}
