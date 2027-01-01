use super::*;

#[test]
fn the_sidebar_shows_one_folder_alone_until_all_files_is_pressed() {
    let Listed {
        mut fixture,
        folder,
        inside,
    } = listed();
    let shown = |fixture: &Fixture, id: Uuid| fixture.test.shown(&format!("file-tree.{id}.row"));

    fixture.choose_more(folder.id, "Show only this in sidebar");
    assert!(shown(&fixture, folder.id));
    assert!(shown(&fixture, inside[0].id));
    assert!(!shown(&fixture, MY_FILES));
    assert!(!fixture.test.shown("file-tree.places.row"));
    fixture
        .test
        .snapshot("the_sidebar_shows_one_folder_alone_until_all_files_is_pressed");

    fixture.test.click("file-tree.all-files");
    fixture.settle();
    assert!(shown(&fixture, MY_FILES));
    assert!(!fixture.test.shown("file-tree.all-files"));
}
