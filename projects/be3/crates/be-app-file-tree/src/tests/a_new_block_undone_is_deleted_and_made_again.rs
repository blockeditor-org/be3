use be_sdk_beui::beui::Key;

use super::*;

/// On a phone, whose files show Undo and Redo, a new workspace is taken back and made again as
/// what the pane puts anywhere is.
#[test]
fn a_new_block_undone_is_deleted_and_made_again() {
    let mut fixture = phone();
    my_files(&mut fixture, Vec::new());
    fixture.settle();
    fixture.test.click("file-tree.new");
    fixture.settle();
    fixture.test.click("file-tree.new-workspace");
    fixture.settle();
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();
    let asked = fixture.test.take_block_commands();
    let change = asked.iter().find_map(|(_, command)| match command {
        BlockCommand::Place { change, parent, .. } => {
            assert_eq!(*parent, BlockParent::Root.encode());
            Some(*change)
        }
        _ => None,
    });
    let change = change.expect("the host remembers it as put there");

    for (button, undone) in [
        ("file-tree.undo", true),
        ("file-tree.redo", false),
        ("file-tree.undo", true),
    ] {
        fixture.test.click(button);
        fixture.settle();
        let (changes, taken_back, reply) = step_asked(&mut fixture).expect("a step is asked for");
        assert_eq!((changes, taken_back), (vec![change], undone));
        answer_step(&mut fixture, reply, be_sdk_beui::Stepped::Made);
    }
    assert!(!fixture.test.shown("file-tree.undo"));
    fixture
        .test
        .snapshot("a_new_block_undone_is_deleted_and_made_again");
}
