use super::*;

/// Where the label of the files' row `name` starts, which nests deeper for a block in a folder.
fn indent(host: &mut HostTest, name: &str) -> f32 {
    let tree = host.tree();
    let mut lines = tree.lines();
    lines
        .find(|line| {
            line.trim_start()
                .starts_with(&format!("TreeItem \"{name}\""))
        })
        .and_then(|_| lines.next())
        .and_then(|label| label.split(" at ").nth(1)?.split(',').next()?.parse().ok())
        .unwrap_or_else(|| panic!("the files list {name}:\n{tree}"))
}

/// A block dragged onto a folder in the files moves into it: the files pane asks its host to
/// move it (a transfer), which the stack the root reaches does, and the block shows in the
/// folder, nested a level deeper than it.
#[test]
fn a_block_dragged_onto_a_folder_in_the_files_moves_into_it() {
    let mut host = HostTest::start(Options::default());
    start_adding_folder_to_my_files(&mut host);
    host.type_text("Archive");
    host.key("Enter");
    host.wait("TreeItem \"Archive\"");
    start_adding_to_my_files(&mut host, "Text");
    host.type_text("Recipes");
    host.key("Enter");
    host.wait("TreeItem \"Recipes\"");
    host.synced();
    assert_eq!(
        indent(&mut host, "Recipes"),
        indent(&mut host, "Archive"),
        "both start in My files"
    );

    drag_row(&mut host, "TreeItem \"Recipes\"", "TreeItem \"Archive\"");
    host.synced();
    let unfolds = row_part(&mut host, "Archive", "chevron");
    host.click(&unfolds);
    assert!(
        indent(&mut host, "Recipes") > indent(&mut host, "Archive"),
        "the block moved into the folder"
    );
    host.snapshot("a_block_dragged_onto_a_folder_in_the_files_moves_into_it");
    host.close();
}
