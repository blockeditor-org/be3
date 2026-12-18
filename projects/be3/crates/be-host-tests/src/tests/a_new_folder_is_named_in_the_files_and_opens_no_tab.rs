use super::*;

/// A folder has no editor (projects/be3/guides/blocks/workspaces.md): made from the files, it is named in
/// place there and left selected, and no tab opens for it.
#[test]
fn a_new_folder_is_named_in_the_files_and_opens_no_tab() {
    let mut host = HostTest::start(Options::default());
    start_adding_folder_to_my_files(&mut host);
    host.type_text("Archive");
    host.key("Enter");
    host.wait("TreeItem \"Archive\" selected");
    assert!(
        !host.shown("Pane \"Archive\"") && !host.shown("Pane \"Folder\""),
        "no tab opens for the folder"
    );
    host.snapshot("a_new_folder_is_named_in_the_files_and_opens_no_tab");
    host.close();
}
