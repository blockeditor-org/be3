use super::*;

#[test]
fn an_editor_closed_while_its_menu_is_open_takes_the_menu_with_it() {
    // A text's menu is open as its tab closes, closing its editor: the menu goes with it, a
    // press where it was reaches what is under it, and another menu opens as ever.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["click", "#text.surface", "right"]);
    host.run(&["settle"]);
    let item = host
        .tree()
        .lines()
        .find(|line| line.trim_start().starts_with("MenuItem "))
        .map(str::to_owned)
        .expect("the text's menu opens");
    let at = item
        .split(" at ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .expect("the tree says where the item is")
        .to_owned();
    assert!(
        host.run(&["hit", &at]).contains("Anchored"),
        "a press on the menu reaches it"
    );
    host.click("Button \"Close tab\"");
    host.gone("#text.surface");
    host.run(&["settle"]);
    assert_eq!(host.count("MenuItem"), 0, "the menu went with its editor");
    let under = host.run(&["hit", &at]);
    assert!(
        !under.contains("Anchored"),
        "a press where it was reaches what is under it:\n{under}"
    );
    host.run(&["click", "TreeItem \"My files\"", "right"]);
    host.wait("#file-tree.open-page");
    host.key("Escape");
    host.gone("#file-tree.open-page");
    host.close();
}
