use super::*;

#[test]
fn the_more_card_hangs_on_its_tab_and_leaves_the_files_usable() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.click("#infinite-canvas.dock.block");
    host.click("#picker.more");
    host.wait("#picker.search");
    host.type_text("check");
    host.wait("ListBoxOption \"Checklist\" selected #picker.item.");
    host.snapshot("the_more_card_hangs_on_its_tab_and_leaves_the_files_usable");

    host.click("TreeItem \"Canvas\"");
    host.gone("#picker.search");
    // The files take a press beside the card, which closes it.
    host.wait("TreeItem \"Canvas\" selected");
    host.click("#infinite-canvas.dock.block");
    host.click("#picker.more");
    host.wait("#picker.search");
    host.type_text("check");
    host.click("ListBoxOption \"Checklist\" selected #picker.item.");
    host.gone("#picker.search");
    host.wait("GenericContainer #infinite-canvas.entity.");
    host.close();
}
