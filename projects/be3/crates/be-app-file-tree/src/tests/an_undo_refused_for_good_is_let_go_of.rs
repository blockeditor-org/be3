use super::*;

/// A step the host can make later is asked for again, and one it never can is let go of.
#[test]
fn an_undo_refused_for_good_is_let_go_of() {
    let mut fixture = editor();
    let [dragged, deleted] = acts(&mut fixture);
    let fixture = &mut fixture;
    let undo = step(fixture, Key::Z, Stepped::Later);
    assert_eq!(step(fixture, Key::Z, Stepped::Never), undo);

    let undo = Some((deleted.clone(), true));
    assert_eq!(step(fixture, Key::Z, Stepped::Made), undo);
    let redo = Some((deleted, false));
    assert_eq!(step(fixture, Key::Y, Stepped::Never), redo);
    assert_eq!(step(fixture, Key::Y, Stepped::Made), None);
    let undo = Some((dragged, true));
    assert_eq!(step(fixture, Key::Z, Stepped::Made), undo);
}
