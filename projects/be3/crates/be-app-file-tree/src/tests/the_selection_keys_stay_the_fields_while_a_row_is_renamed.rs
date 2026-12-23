use be_sdk_beui::beui::Key;
use be_sdk_beui::{BlockInfo, BlockParent};

use super::*;

#[test]
fn the_selection_keys_stay_the_fields_while_a_row_is_renamed() {
    let mut fixture = editor();
    let (notes, plans) = (Uuid::from_u128(5), Uuid::from_u128(6));
    let listed = [(notes, "Notes"), (plans, "Plans")].map(|(id, name)| {
        let mut listed = BlockInfo::new(id, Uuid::from_u128(1), BlockParent::Block(MY_FILES));
        listed.set_name(name);
        listed
    });
    my_files(&mut fixture, listed.to_vec());
    fixture.settle();
    let row = |id: Uuid| format!("file-tree.{id}.row");
    fixture.test.click(row(notes));
    fixture.settle();
    fixture.test.key(Key::F2, Modifiers::NONE);
    fixture.settle();
    fixture.test.type_text("Ideas");
    fixture.test.key(Key::Space, Modifiers::CTRL);
    fixture.test.key(Key::A, Modifiers::CTRL);
    fixture.test.type_text("Drafts");
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(
        fixture.test.take_renames(),
        vec![(notes, Some("Drafts".to_owned()))],
        "Ctrl+A selected what the field holds, not the rows"
    );
}
