use super::*;

#[test]
fn a_folder_selected_in_the_tree_leaves_the_open_file_marked() {
    let mut test = alone(WIDE, Page::Tree);
    test.frame(Vec::new());
    test.click("demo.tree.2.row");
    test.frame(Vec::new());
    let root = test.document().root().expect("the demo has a root");
    assert!(
        showing(test.document(), root, "main.rs is open") > 0,
        "a click on a file selects and opens it"
    );
    test.click("demo.tree.0.row");
    test.frame(Vec::new());
    assert!(
        showing(test.document(), root, "main.rs is open") > 0,
        "a folder is selected and opens nothing"
    );
    test.snapshot("tree_with_a_folder_selected_and_a_file_open");
}
