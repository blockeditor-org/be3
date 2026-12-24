use super::*;

#[test]
fn new_windows_open_down_a_cascade_and_shrink_only_where_no_room_is_left() {
    let work = Rect::from_min_size(Pos2::new(10.0, 10.0), vec2(1000.0, 600.0));
    let small = vec2(300.0, 200.0);
    let mut taken = Vec::new();
    let mut open = |size: Vec2| {
        let rect = cascaded(size, work, &taken);
        taken.push(rect.min);
        rect
    };
    assert_eq!(
        open(small),
        Rect::from_min_size(Pos2::new(90.0, 90.0), small)
    );
    assert_eq!(
        open(small),
        Rect::from_min_size(Pos2::new(122.0, 122.0), small),
        "a step on from the one before"
    );
    let large = vec2(960.0, 640.0);
    assert_eq!(
        open(large),
        Rect::from_min_size(Pos2::new(50.0, 10.0), vec2(960.0, 600.0)),
        "one with little room starts nearer the corner"
    );
    assert_eq!(
        open(large),
        Rect::from_min_max(Pos2::new(82.0, 42.0), work.max),
        "a second leaves the first's corner to be seen"
    );

    taken.remove(0);
    assert_eq!(
        cascaded(small, work, &taken).min,
        Pos2::new(90.0, 90.0),
        "a step left free is taken again"
    );
}
