use super::*;

/// Three folders deep and into a canvas there: Back goes a level, the path to any of them, and one
/// a text links to opens over the files.
#[test]
fn folders_of_the_files_are_pages_gone_into_and_back_from() {
    for phone in [false, true] {
        let mut host = HostTest::start(Options::default());
        goes_into(&mut host, "My files");
        makes_a_folder(&mut host, "Outer");
        let menu = row_menu(&mut host, "Outer");
        host.click(&menu);
        host.click("MenuItem \"Copy\"");
        let copied = host.run(&["clipboard"]);
        let link = copied.split_whitespace().last().expect("a link").to_owned();
        start_adding_to_my_files(&mut host, "Text");
        host.key("Enter");
        host.click("#text.surface");
        host.type_text(&format!(" {link}"));
        goes_into(&mut host, "Outer");
        makes_a_folder(&mut host, "Inner");
        goes_into(&mut host, "Inner");
        files_does(&mut host, "new");
        choose_type(&mut host, "Canvas");
        host.wait("Pane \"Canvas\"");
        host.synced();
        if phone {
            host.become_a_phone("390x844");
        } else {
            host.snapshot("folders_of_the_files_are_pages_gone_into_and_back_from");
        }
        let back = if phone { FOLDER } else { "#dock.editors.back" };

        let leaves = if phone { back } else { "Tab \"Inner\"" };
        host.pause(600);
        host.click(leaves);
        lists_what_is_in(&mut host, "Inner");
        host.click("TreeItem \"Canvas\"");
        host.wait("Pane \"Canvas\"");
        host.pause(600);
        assert!(!host.shown("SearchInput \"Search Inner\""));
        host.click(leaves);
        lists_what_is_in(&mut host, "Inner");
        host.click(back);
        lists_what_is_in(&mut host, "Outer");
        goes_into(&mut host, "Inner");
        goes_up_to(&mut host, "My files");
        lists_what_is_in(&mut host, "My files");
        host.click("TreeItem \"Text\"");
        host.wait("Pane \"Text\"");
        host.pause(600);
        host.click("Label value=\" Outer \"");
        host.click("#text.embed.0.open");
        lists_what_is_in(&mut host, "Outer");
        let first = if phone { "Files" } else { "My files" };
        goes_up_to(&mut host, first);
        lists_what_is_in(&mut host, if phone { "files" } else { first });
        assert!(!host.shown(back), "nothing lies beneath them");
        host.close();
    }
}
