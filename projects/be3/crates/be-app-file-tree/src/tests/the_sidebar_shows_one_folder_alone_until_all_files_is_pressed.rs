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

    // It folds as it does among the others.
    let chevron = format!("file-tree.{}.chevron", folder.id);
    fixture.test.click(&chevron);
    fixture.settle();
    assert!(shown(&fixture, folder.id));
    assert!(!shown(&fixture, inside[0].id));
    fixture.test.click(&chevron);
    fixture.settle();
    assert!(shown(&fixture, inside[0].id));

    fixture.test.click("file-tree.all-files");
    fixture.settle();
    assert!(shown(&fixture, MY_FILES));
    assert!(!fixture.test.shown("file-tree.all-files"));
    assert!(shown(&fixture, inside[0].id), "it is open as it was alone");
}
