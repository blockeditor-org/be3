use super::*;

/// The note is outside the tiles' scroll, so nothing takes the press and the files hear it go
/// down but never lift.
#[test]
fn a_middle_press_on_an_empty_folders_note_holds_no_row() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let folder = Uuid::from_u128(4);
    let small = named_block(5, PLAIN, folder, "Small");
    let large = named_block(6, PLAIN, folder, "Large");
    let ids = [small.id, large.id];
    let listed = folder_of(&mut fixture, 4, "Projects", Vec::new());
    my_files(&mut fixture, vec![listed]);
    fixture.settle();
    let query = be_sdk_beui::BlockQuery::References(folder);
    fixture.test.store().leave_listing(query);
    for item in ["Largest first", "Large icons"] {
        fixture.open_menu(folder);
        fixture.click_item("View");
        fixture.click_item(item);
    }
    fixture.settle();

    let note = fixture.test.rect_of("file-tree.icons.note").center();
    fixture.test.click_with(note, PointerButton::Middle);
    fixture.host.set_blocks(query, vec![small, large]);
    fixture.sizes(folder, [(ids[0], 10), (ids[1], 3_000)]);
    fixture.test.step(vec![Input::PointerLeft]);
    let left = |fixture: &Fixture, id| fixture.row(id).left();
    assert!(
        left(&fixture, ids[1]) < left(&fixture, ids[0]),
        "largest first"
    );
    fixture.sizes(folder, [(ids[0], 5_000), (ids[1], 3_000)]);
    assert!(
        left(&fixture, ids[0]) < left(&fixture, ids[1]),
        "nothing is pressed, so the grown one moves"
    );
}
