use super::*;

/// From the settings of a folder to the tags of the workspace it is in, which lie over them, and
/// from a tag to the text it is on, a document in a tab of its own.
#[test]
fn a_folders_settings_lead_to_the_tags_above_and_to_a_block_a_tag_is_on() {
    let mut host = HostTest::start(Options::default());
    goes_into(&mut host, "My files");
    makes_a_folder(&mut host, "Outer");
    start_adding_to_my_files(&mut host, "Text");
    host.key("Enter");
    opens_from_its_menu(
        &mut host,
        "Text",
        &[
            "#file-tree.more",
            "#file-tree.tags",
            "#file-tree.tags.manage",
        ],
    );
    host.click("#tags.new-name");
    host.type_text("Work");
    host.click("#tags.add");
    opens_from_its_menu(
        &mut host,
        "Text",
        &[
            "#file-tree.more",
            "#file-tree.tags",
            "MenuItemCheckBox \"Work\"",
        ],
    );

    opens_from_its_menu(
        &mut host,
        "Outer",
        &["#file-tree.more", "#file-tree.settings"],
    );
    host.wait("From above");
    assert!(
        !host.shown("#dock.editors.back"),
        "the settings of a folder are the first page of their tab"
    );
    host.click("Button \"Open its settings\"");
    host.wait("#tags.new-name");
    host.pause(600);
    host.snapshot("a_folders_settings_lead_to_the_tags_above_and_to_a_block_a_tag_is_on");
    host.click("Button \"Open\"");
    host.wait("Tab \"Text\" selected");
    host.wait("#text.surface");
    host.close();
}

/// Chooses `rows`, each in the menu of the one before, from the menu of the files' row `title`.
fn opens_from_its_menu(host: &mut HostTest, title: &str, rows: &[&str]) {
    let menu = row_menu(host, title);
    host.click(&menu);
    for row in rows {
        host.click(row);
    }
    host.key("Escape");
}
