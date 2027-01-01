use super::*;

/// The document's dock is joined to its tab's, so what the tab names is placed anew for it to change.
#[test]
fn a_document_open_in_a_tab_opens_there_in_another_editor() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("A line of the text.");
    host.run(&["settle"]);
    host.run(&["click", "TreeItem \"A line of the text.\"", "right"]);
    host.click("#file-tree.more");
    host.click("#file-tree.open-with");
    host.click("MenuItem \"Debug view\"");
    host.wait("Pane \"Debug view\"");
    host.gone("#text.surface");
    host.gone("#text.format");
    host.close();
}
