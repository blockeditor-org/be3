use super::*;

#[test]
fn a_first_page_leaves_what_it_stands_beside_room_and_keeps_its_width() {
    let mut spec = first_page_beside(&[2, 3], &[]);
    if let Some(DockSpecNode::Split { size, .. }) = &mut spec.main {
        *size = SplitSize::First(500.0);
    }
    let mut state = DockState::default();
    state.reconcile(&spec);
    let beside = leaf_of(&state, 1);
    let width = |width: f32| {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 600.0));
        let layout = layout_surface(&state, state.main(), area, 0.0);
        layout.leaf_rect(beside).expect("it is laid out").width()
    };
    assert_eq!(width(1400.0), 500.0);
    assert_eq!(width(1000.0), 1000.0 - MIN_BESIDE_LENGTH);
    assert_eq!(width(1400.0), 500.0);
}
