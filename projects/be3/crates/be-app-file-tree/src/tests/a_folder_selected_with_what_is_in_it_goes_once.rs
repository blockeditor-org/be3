use super::*;

#[test]
fn a_folder_selected_with_what_is_in_it_goes_once() {
    let Listed {
        mut fixture,
        folder,
        inside: [first, ..],
    } = listed();
    click_with(&mut fixture, first.id, Modifiers::NONE);
    click_with(&mut fixture, folder.id, Modifiers::CTRL);
    fixture.test.take_block_commands();
    fixture.choose(first.id, "Delete");
    let deleted: Vec<_> = fixture
        .test
        .take_block_commands()
        .into_iter()
        .map(|(block, _)| block)
        .collect();
    assert_eq!(deleted, [folder.id]);
}
