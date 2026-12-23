use super::*;
use beui_view::reactive::RootScope;

/// 48 of a list's 400 points are covered at its end, as by a bar it scrolls under: its band is the
/// 40 above those, and goes on under them.
#[test]
fn a_scrollers_edge_band_starts_past_what_covers_its_edge() {
    let _scope = RootScope::new();
    let scroller = EdgeScroller {
        id: 0,
        node: NodeRef::new(),
        edges: Rc::new(|| [[None; 2], [None, Some(48.0)]]),
        scroll: Rc::new(|_: Option<Vec2>| {}),
    };
    let list = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 400.0));
    let depth = |y: f32| scroller.depth(list, pos2(50.0, y));
    assert_eq!(depth(311.0), None);
    assert_eq!(depth(322.0), Some(vec2(0.0, 10.0)));
    assert_eq!(depth(390.0), Some(vec2(0.0, 78.0)));
    assert_eq!(depth(1.0), None, "it is at its start already");
}
