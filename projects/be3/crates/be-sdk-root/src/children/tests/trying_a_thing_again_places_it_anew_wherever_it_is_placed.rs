use super::*;

/// Shown in two places, one of them inside another child, what apps stopped on too often is let
/// go of in both once either asks for it again, for the next settle to open; the rest stay.
#[test]
fn trying_a_thing_again_places_it_anew_wherever_it_is_placed() {
    let around = up(2, ChildMode::Live);
    let within = up(1, ChildMode::Live);
    let asked = thing(&within.shown);
    *around.editor.nested.borrow_mut() = placing(vec![within, up(3, ChildMode::Live)]);
    let mut children = placing(vec![up(1, ChildMode::Live), around]);
    children.reopen_child(EditorInstanceId(1), ChildId(1));
    assert_eq!(children.shown.len(), 2, "nothing stopped on it yet");
    let _closed = (0..3)
        .filter_map(|instance| {
            let asked = asked.clone();
            stops::stopped(asked, instance, "Canvas", "it trapped", Duration::ZERO)
        })
        .last()
        .expect("given up on");
    children.reopen_child(EditorInstanceId(1), ChildId(1));
    assert_eq!(stops::given_up(&asked, Duration::ZERO), None);
    let left: Vec<ChildId> = children.shown.iter().map(|child| child.child).collect();
    assert_eq!(left, [ChildId(2)]);
    let nested = children.shown[0].editor.nested.borrow();
    let left: Vec<ChildId> = nested.shown.iter().map(|child| child.child).collect();
    assert_eq!(left, [ChildId(3)]);
}
