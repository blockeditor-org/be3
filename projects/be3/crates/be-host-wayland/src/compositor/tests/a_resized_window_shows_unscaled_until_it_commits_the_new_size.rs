use super::*;

#[test]
fn a_resized_window_shows_unscaled_until_it_commits_the_new_size() {
    let (mut harness, _device, _queue) = Harness::with_gpu();
    let (window, id) = harness.open();
    let shows = |harness: &mut Harness| {
        let picture = harness.compositor().windows().picture(id);
        let picture = picture.expect("the window is pictured");
        let shown: Vec<_> = picture.surfaces().map(|it| (it.rect, it.uv)).collect();
        shown
    };
    let whole = |size: Vec2| {
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        [(Rect::from_min_size(Pos2::ZERO, size), uv)]
    };

    let drawn = Vec2::new(300.0, 200.0);
    for size in [Vec2::new(500.0, 360.0), Vec2::new(200.0, 100.0)] {
        let placed = Placed::upright(Rect::from_min_size(BAR.left_bottom(), size));
        harness.place(id, Some(placed));
        assert_eq!(
            harness.client.received.size,
            Some((size.x as i32, size.y as i32)),
            "the client is told the size it is placed at"
        );
        assert_eq!(
            shows(&mut harness),
            whole(drawn),
            "before the client answers its buffer keeps its own size, at the window's corner"
        );
    }

    harness.acknowledge(&window);
    harness.client.attach_unsent(&window, 200, 100);
    harness.settle();
    assert_eq!(shows(&mut harness), whole(Vec2::new(200.0, 100.0)));
}
