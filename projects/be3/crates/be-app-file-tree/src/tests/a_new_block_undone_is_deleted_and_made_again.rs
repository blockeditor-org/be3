use be_sdk_beui::beui::Key;

use super::*;

/// A new workspace is taken back and made again, as what the pane puts anywhere is, from the menu
/// too, which is where a phone has it.
#[test]
fn a_new_block_undone_is_deleted_and_made_again() {
    let mut fixture = phone();
    my_files(&mut fixture, Vec::new());
    fixture.settle();
    fixture.test.click("file-tree.new-workspace.row");
    fixture.settle();
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();
    let asked = fixture.test.take_block_commands();
    let change = asked.iter().find_map(|(_, command)| match command {
        BlockCommand::Place { change, parent, .. } => {
            assert_eq!(*parent, BlockParent::Root);
            Some(*change)
        }
        _ => None,
    });
    let change = change.expect("the host remembers it as put there");

    for (button, undone) in [
        ("editor.undo", true),
        ("editor.redo", false),
        ("editor.undo", true),
    ] {
        fixture.test.pick_menu(button);
        fixture.settle();
        let (changes, taken_back, reply) = step_asked(&mut fixture).expect("a step is asked for");
        assert_eq!((changes, taken_back), (vec![change], undone));
        answer_step(&mut fixture, reply, be_sdk_beui::Stepped::Made);
    }
    assert!(!fixture.test.menu_entry("editor.undo").enabled);
    fixture
        .test
        .snapshot("a_new_block_undone_is_deleted_and_made_again");
}
