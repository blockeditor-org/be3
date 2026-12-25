use super::*;

#[test]
fn a_block_selected_in_two_places_is_copied_and_moved_once() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let note = named_block(5, PLAIN, MY_FILES, "Note");
    let folder = folder_of(&mut fixture, 4, "Folder", vec![note.clone()]);
    let into = folder_of(&mut fixture, 6, "Into", Vec::new());
    my_files(
        &mut fixture,
        vec![into.clone(), folder.clone(), note.clone()],
    );
    fixture.settle();
    expand(&mut fixture, &folder, vec![note.clone()]);
    let rows = fixture.places(note.id);
    assert_eq!(rows.len(), 2, "the link and the block itself");
    fixture.test.click(rows[0]);
    fixture.test.step(vec![Input::Modifiers(Modifiers::CTRL)]);
    fixture.test.click(rows[1]);
    fixture.test.step(vec![Input::Modifiers(Modifiers::NONE)]);
    fixture.settle();
    fixture.test.take_block_commands();

    fixture.lift_at(rows[0]);
    let middle = fixture.row(into.id).center();
    assert!(fixture.carry(middle));
    fixture.put_down(middle);
    assert_eq!(
        fixture.test.take_block_commands(),
        [(
            note.id,
            BlockCommand::Move {
                block_type: PLAIN.into_bytes(),
                source: BlockParent::Block(MY_FILES).encode(),
                destination: into.id.into_bytes(),
                is_reference: false,
            }
        )],
        "the block itself goes, once"
    );
}
