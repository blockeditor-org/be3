use super::*;

/// From the search that Ctrl+K opens, what is not there is made with the name typed, in the
/// workspace that holds the document shown.
#[test]
fn new_adds_where_the_document_shown_lies() {
    let mut host = HostTest::start(Options::default());
    files_does(&mut host, "new-workspace");
    host.wait("TextInput \"Name\" value=\"New workspace\" focused");
    host.type_text("Team");
    host.key("Enter");
    host.wait("TreeItem \"Team\"");
    let team = file_row(&mut host, "Team");
    host.run(&["click", &team, "right"]);
    host.click("#file-tree.more");
    host.click("#file-tree.add");
    host.wait("Heading \"New in Team\"");
    choose_type(&mut host, "Text");
    host.wait("Pane \"Text\"");
    host.key("Enter");
    host.click("#text.surface");

    host.key("ctrl+k");
    host.wait("#picker.page");
    host.type_text("Packing");
    host.wait("ListBoxOption \"New “Packing”, in Team\"");
    host.click("#picker.create.named");
    host.wait("Heading \"New in Team\"");
    host.wait("TextInput \"Name\" value=\"Packing\"");
    // The page slides in.
    host.pause(600);
    host.run(&["settle"]);
    host.snapshot("new_from_the_search_has_the_name_typed");
    choose_type(&mut host, "Checklist");
    host.wait("Tab \"Packing\" selected");
    host.wait("TreeItem \"Team\" description=\"2 items\"");
    host.close();
}
