use super::*;

#[test]
fn a_reopened_workspace_with_no_file_open_shows_my_files() {
    let (mut fixture, _) = profiled_sized(Some(WIDE), None);
    assert!(fixture.says("No files of your own"));
    assert_eq!(fixture.open_tabs(), 0, "their tab is never closed");

    let layout = profile(&mut fixture)
        .stored(SavedLayout::ID)
        .cloned()
        .expect("the layout is saved in the profile");
    let (mut reopened, _) = profiled_sized(Some(WIDE), Some(layout));
    reopened.settle();
    assert!(reopened.says("No files of your own"));
}
