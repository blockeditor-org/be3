use super::*;

const TITLE: &str = "Heading \"Revision history\"";

/// From More: wide, beside the text in its tab; on a phone a page over it, which back returns from.
#[test]
fn history_opens_beside_its_document_and_a_restart_does_not_show_it() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Recipes");
    host.synced();
    host.click(MORE);
    host.click(HISTORY);
    host.wait(TITLE);
    host.wait("Current");
    assert!(host.shown("#text.surface"), "it opens beside the text");
    // Its row beneath names it too.
    host.run(&["click", "430,14", "right"]);
    host.wait("MenuItem \"Close tab\"");
    assert!(!host.shown("MenuItem \"Separate documents\""));
    host.key("Escape");

    host.restart();
    host.wait("#text.surface");
    host.run(&["settle"]);
    assert!(!host.shown(TITLE) && !host.shown("Tab \"History\""));

    host.become_a_phone("390x844");
    host.pause(600);
    goes_into(&mut host, "My files");
    let row = file_row(&mut host, "Recipes");
    host.click(&row);
    host.wait("#text.surface");
    host.pause(600);
    host.click("#dock.menu");
    host.pause(600);
    host.click("#dock.menu.workspace.history");
    host.pause(600);
    host.wait(TITLE);
    assert!(!host.shown("#text.surface"), "it is a page over the text");
    host.snapshot("on_a_phone_a_documents_history_is_a_page_over_it");
    host.click("#dock.back");
    host.pause(600);
    host.wait("#text.surface");
    host.gone(TITLE);
    host.close();
}
