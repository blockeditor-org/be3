use be_sdk_beui::beui::clipboard::Blocks;

use super::*;

#[test]
fn a_row_dragged_out_is_a_block_elsewhere_and_is_taken_back_once_its_row_is_gone() {
    let mut fixture = editor();
    let notes = named_block(6, PLAIN, MY_FILES, "Notes");
    let todo = named_block(7, PLAIN, MY_FILES, "Todo");
    my_files(&mut fixture, vec![notes.clone(), todo.clone()]);
    fixture.settle();

    fixture.lift(todo.id);
    let started = fixture.test.take_drags();
    let [Some(start)] = &started[..] else {
        panic!("the row left the files once: {started:?}");
    };
    assert_eq!(start.label, "Todo");
    let blocks = start.items.iter().find_map(|item| item.decode::<Blocks>());
    let ids: Vec<Uuid> = blocks
        .unwrap()
        .blocks
        .iter()
        .map(|block| block.id)
        .collect();
    assert_eq!(ids, [todo.id]);
    assert!(fixture.row(todo.id).contains(start.rect.center()));

    let nowhere = fixture.row(notes.id).center();
    fixture.put_down(nowhere);
    assert_eq!(fixture.test.take_drops(), [None], "a note takes no block");

    fixture.lift(todo.id);
    assert_eq!(fixture.test.take_drags().len(), 1);
    my_files(&mut fixture, vec![notes]);
    fixture.settle();
    assert_eq!(
        fixture.test.take_drags(),
        [None],
        "someone deleted what is dragged"
    );
}
