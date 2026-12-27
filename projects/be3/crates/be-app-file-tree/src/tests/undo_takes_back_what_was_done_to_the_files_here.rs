use super::*;

/// A drag of two files, a delete and a rename, each undone and one done again with the frame's own
/// Undo and Redo keys: each exactly by the ids it went by, one after the other.
#[test]
fn undo_takes_back_what_was_done_to_the_files_here() {
    let mut fixture = editor();
    let [dragged, deleted] = acts(&mut fixture);
    let fixture = &mut fixture;
    let (renamed, undone) = step(fixture, Key::Z, Stepped::Made).expect("the name is taken back");
    assert_eq!((renamed.len(), undone), (1, true));

    // Two more pressed before the host answers the first.
    press(fixture, Key::Z, Modifiers::CTRL);
    press(fixture, Key::Z, Modifiers::CTRL);
    let (asked, undone, reply) = step_asked(fixture).expect("the delete is taken back first");
    assert_eq!((asked, undone), (deleted.clone(), true));
    answer_step(fixture, reply, Stepped::Made);
    let (asked, undone, reply) = step_asked(fixture).expect("then the drag");
    assert_eq!((asked, undone), (dragged.clone(), true));
    answer_step(fixture, reply, Stepped::Made);
    assert_eq!(step(fixture, Key::Z, Stepped::Made), None);

    let redo = Some((dragged, false));
    assert_eq!(step(fixture, Key::Y, Stepped::Made), redo);
    // Something else done: what was taken back is gone.
    fixture.choose(Uuid::from_u128(6), "Delete");
    assert_eq!(step(fixture, Key::Y, Stepped::Made), None);

    // And one done while an undo waits for the one before it: that undo is let go of.
    press(fixture, Key::Z, Modifiers::CTRL);
    press(fixture, Key::Z, Modifiers::CTRL);
    let (_, _, reply) = step_asked(fixture).expect("the delete is taken back");
    changes(fixture);
    fixture.choose(Uuid::from_u128(5), "Delete");
    let last = changes(fixture);
    answer_step(fixture, reply, Stepped::Made);
    assert!(step_asked(fixture).is_none());
    let undo = Some((last, true));
    assert_eq!(step(fixture, Key::Z, Stepped::Made), undo);
}
