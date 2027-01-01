use super::*;

/// The canvas a deck shows as its page goes and comes back with the deck, so only the deck is said
/// to be deleted, and what is said of either names it.
#[test]
fn a_deleted_deck_says_so_once_with_a_slide_as_its_page() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Presentation");
    host.click("#presentation.add");
    choose_type(&mut host, "Title page");
    host.wait("Slide 1 of 1");
    let more = row_menu(&mut host, "Presentation");
    host.click(&more);
    host.click("MenuItem \"Delete\"");
    host.wait("#workspace.deleted.restore");
    host.run(&["settle"]);
    assert_eq!(host.count("GenericContainer #workspace.deleted at"), 1);
    let tree = host.tree();
    let (_, after) = tree
        .split_once("#workspace.deleted at")
        .expect("it is said once");
    let pane = after.split("Pane ").next().unwrap_or_default();
    assert!(
        pane.contains("#workspace.block"),
        "it is read before the page:\n{tree}"
    );
    host.snapshot("a_deleted_deck_says_so_once_with_a_slide_as_its_page");
    host.close();
}
