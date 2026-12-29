use super::*;

/// A file picked in a phone's sheet opens as a tab of the editor whose sheet it is, which is given
/// the keyboard while that sheet is still on its way out: the keyboard goes on to the file once the
/// sheet is gone.
#[test]
fn a_view_hands_the_keyboard_on_once_its_editors_popover_is_gone() {
    let mut filling = up(7, ChildMode::Live);
    filling.placement.own_frame = true;
    let mut children = placing(vec![filling]);
    let mut view = screen();
    view.metrics.logical = be_lib_geometry::vec2(100.0, 100.0);
    children.requests = vec![view];
    children.handing = Some(PLACER);
    let traps = |editor: EditorInstanceId| editor == EditorInstanceId(1);
    for _ in 0..3 {
        assert_eq!(children.keyboard(&traps, Some(PLACER), &|_| true), None);
    }
    let mut moved = || keyboard(&mut children, Some(PLACER), &[]);
    assert_eq!(
        moved().or_else(moved),
        Some(KeyboardMove::Into(LayerId(207)))
    );
}
