use super::*;

/// What one person moves and another resizes by its top left corner ends moved and resized: the
/// one writes where the thing is, the other its box within that.
#[test]
fn a_move_writes_where_a_thing_is_and_a_resize_its_box() {
    let entity = rectangle();
    let base = canvas_run(
        &CanvasContent::default(),
        InfiniteCanvasOperation::Add {
            entity: Box::new(entity.clone()),
            pixels: None,
        },
    );
    let mut moved = entity.clone();
    moved.shift(CanvasPoint::new(100.0, 0.0));
    let mut resized = entity;
    resized.set_transform(CanvasTransform::new(
        CanvasPoint::new(-5.0, -5.0),
        CanvasPoint::new(20.0, 20.0),
        0.0,
    ));
    let [moved, resized] = [moved, resized].map(|entity| {
        let entities = vec![entity];
        Canvas::edit_in(&base, &InfiniteCanvasOperation::Update { entities })
    });
    assert_eq!((moved.0.len(), resized.0.len()), (1, 1));
    for edits in [[moved.clone(), resized.clone()], [resized, moved]] {
        let [held] = Canvas::entities(&edited(&base, edits)).try_into().unwrap();
        assert_eq!(
            held.transform(),
            CanvasTransform::new(
                CanvasPoint::new(95.0, -5.0),
                CanvasPoint::new(20.0, 20.0),
                0.0
            )
        );
    }
}
