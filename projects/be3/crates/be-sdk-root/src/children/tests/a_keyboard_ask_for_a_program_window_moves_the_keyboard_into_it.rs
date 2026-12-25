use be_sdk_api::HostWindowId;

use super::*;

/// A dock gives a program window's tab the keyboard as any child's: the root moves it into the
/// window's layer, from another of its windows too, and says its placer has it there.
#[test]
fn a_keyboard_ask_for_a_program_window_moves_the_keyboard_into_it() {
    let mut children = placing(Vec::new());
    for window in [8, 9] {
        let mut placement = placed(rect((0.0, 0.0), (100.0, 100.0)), ChildMode::Live);
        placement.child = ChildId(window);
        placement.content = ChildContent::Window(HostWindowId(window));
        let place = WindowPlace {
            editor: EditorInstanceId(1),
            view: ViewId::MAIN,
            window: HostWindowId(window),
            size: be_lib_geometry::vec2(100.0, 100.0),
        };
        children.windows.push((place, placement));
    }
    let [first, second] = [0, 1].map(|at| children.windows[at].0.layer());
    ask(&mut children, 8, 1);
    let moved = keyboard(&mut children, Some(PLACER), &[]);
    assert_eq!(moved, Some(KeyboardMove::Into(first)));
    ask(&mut children, 9, 2);
    // Not drawn yet: the ask waits.
    assert_eq!(keyboard(&mut children, Some(first), &[second]), None);
    let moved = keyboard(&mut children, Some(first), &[]);
    assert_eq!(moved, Some(KeyboardMove::Into(second)));
    assert_eq!(
        children.focused_into(second),
        vec![(5, EditorInstanceId(1), ChildId(9))]
    );
}
