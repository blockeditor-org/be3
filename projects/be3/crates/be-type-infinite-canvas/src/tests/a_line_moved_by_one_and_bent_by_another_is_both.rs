use super::*;

/// One person drags a line, another its middle, a third puts a point in its last piece and a fourth
/// makes it twice as wide: all of it holds, live and in a merge.
#[test]
fn a_line_moved_by_one_and_bent_by_another_is_both() {
    let at = |x: f32, y: f32| CanvasPoint::new(x, y);
    let line = CanvasEntity::path(&[at(0.0, 0.0), at(100.0, 0.0), at(200.0, 0.0)]);
    let base = canvas_run(
        &CanvasContent::default(),
        InfiniteCanvasOperation::Add {
            entity: Box::new(line.clone()),
            pixels: None,
        },
    );
    let update = |change: &dyn Fn(&mut CanvasEntity)| {
        let mut entity = line.clone();
        change(&mut entity);
        InfiniteCanvasOperation::Update {
            entities: vec![entity],
        }
    };
    let moved = update(&|line| line.shift(at(10.0, 1000.0)));
    let bent = update(&|line| {
        let mut points = line.points().to_vec();
        points[1] = points[1].moved_to(at(100.0, -50.0));
        line.set_points(points);
    });
    let split = update(&|line| {
        let mut points = line.points().to_vec();
        points.insert(2, crate::CanvasPathPoint::new(at(150.0, 30.0)));
        line.set_points(points);
    });
    let widened = update(&|line| {
        let transform = CanvasTransform::new(at(200.0, 0.0), at(400.0, 1.0), 0.0);
        line.set_transform(transform);
    });
    let shown = |content: &CanvasContent| -> Vec<CanvasPoint> {
        let [line] = Canvas::entities(&content).try_into().unwrap();
        line.world_points().iter().map(|point| point.at()).collect()
    };
    let wanted = [
        at(10.0, 1000.0),
        at(210.0, 950.0),
        at(310.0, 1030.0),
        at(410.0, 1000.0),
    ];

    let edits =
        [&moved, &bent, &split, &widened].map(|operation| Canvas::edit_in(&base, operation));
    assert_eq!(shown(&edited(&base, edits.clone())), wanted);
    let [moved, bent, split, widened] = edits;
    assert_eq!(
        shown(&edited(
            &base,
            [widened.clone(), split, bent, moved.clone()]
        )),
        wanted
    );

    let ours = edited(&base, [moved, widened]);
    let theirs = canvas_run(
        &base,
        update(&|line| {
            let mut points = line.points().to_vec();
            points[1] = points[1].moved_to(at(100.0, -50.0));
            points.insert(2, crate::CanvasPathPoint::new(at(150.0, 30.0)));
            line.set_points(points);
        }),
    );
    let (merged, conflicts) = merged(&base, &ours, &theirs);
    assert_eq!((shown(&merged), conflicts), (wanted.to_vec(), 0));
}
