use super::*;

#[test]
fn a_zone_reached_is_held_further_than_it_was_entered() {
    let root = RootScope::new();
    let node = origin(&root);
    let deep = |depth: f32| Rect::from_min_size(pos2(0.0, 0.0), vec2(depth, 100.0));
    let spec = closest([
        Candidate::new(1, deep(24.0), node)
            .zoned(deep(24.0))
            .held_in(deep(48.0)),
        Candidate::new(2, deep(200.0), node).zoned(deep(200.0)),
    ]);
    let mut last = DragFrame::default();
    let mut over = |x: f32| {
        let found = frame(&spec, at(pos2(x, 50.0)), &last);
        last = found.frame;
        found.drop
    };
    assert_eq!(over(40.0), Some(2), "not entered at 40");
    assert_eq!(over(20.0), Some(1));
    assert_eq!(over(40.0), Some(1), "held at 40");
    assert_eq!(over(60.0), Some(2));
    assert_eq!(over(40.0), Some(2), "let go, it must be entered again");
}
