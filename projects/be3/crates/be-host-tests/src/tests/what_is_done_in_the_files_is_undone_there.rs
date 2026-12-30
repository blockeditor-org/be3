use super::*;

/// The files' rows from `from` on, in order, down to the next section.
fn rows(host: &mut HostTest) -> Vec<String> {
    let tree = host.tree();
    let name = |line: &str| {
        let row = line.trim_start().strip_prefix("TreeItem \"")?;
        Some(row.split('"').next()?.to_owned())
    };
    let rows = tree.lines().filter_map(name);
    rows.skip_while(|row| row != "My files")
        .skip(1)
        .take_while(|row| row != "Unfiled" && row != "Shared with me")
        .collect()
}

/// Two files dragged into a folder together, one renamed there, and one deleted: each undo in the
/// files takes one of them back, the drag both files at once, and redo makes them again.
#[test]
fn what_is_done_in_the_files_is_undone_there() {
    let mut host = HostTest::start(Options::default());
    for name in ["Bread", "Soup"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    start_adding_folder_to_my_files(&mut host);
    host.type_text("Archive");
    host.key("Enter");
    host.wait("TreeItem \"Archive\" focused");
    host.synced();
    assert_eq!(rows(&mut host), ["Bread", "Soup", "Archive"]);

    host.click("TreeItem \"Bread\"");
    host.run(&["keydown", "ctrl"]);
    host.click("TreeItem \"Soup\"");
    host.run(&["keyup", "ctrl"]);
    drag_row(&mut host, "TreeItem \"Soup\"", "TreeItem \"Archive\"");
    host.synced();
    let unfolds = row_part(&mut host, "Archive", "chevron");
    host.click(&unfolds);
    assert_eq!(rows(&mut host), ["Archive", "Bread", "Soup"]);
    host.click("TreeItem \"Soup\"");
    host.key("F2");
    host.wait("TextInput \"Name\" value=\"Soup\" focused");
    host.type_text("Stew");
    host.key("Enter");
    host.wait("TreeItem \"Stew\"");
    host.run(&["click", "TreeItem \"Bread\"", "right"]);
    host.click("MenuItem \"Delete\"");
    host.synced();
    let done = ["Archive", "Stew"];
    assert_eq!(rows(&mut host), done);

    for (key, left) in [
        ("ctrl+z", &["Archive", "Bread", "Stew"][..]),
        ("ctrl+z", &["Archive", "Bread", "Soup"]),
        ("ctrl+z", &["Bread", "Soup", "Archive"]),
        ("ctrl+shift+z", &["Archive", "Bread", "Soup"]),
        ("ctrl+shift+z", &["Archive", "Bread", "Stew"]),
        ("ctrl+shift+z", &done),
    ] {
        host.key(key);
        host.synced();
        assert_eq!(rows(&mut host), left, "{key}");
    }
    host.close();
}
