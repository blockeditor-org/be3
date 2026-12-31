use super::*;

#[test]
fn the_picker_hangs_on_its_tab_and_leaves_the_files_usable() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.click("#infinite-canvas.dock.block");
    host.wait("#picker.page");
    host.type_text("check");
    host.run(&["settle"]);
    kind_of_block(&mut host, "Checklist");
    host.snapshot("the_picker_hangs_on_its_tab_and_leaves_the_files_usable");

    host.click("TreeItem \"Canvas\"");
    host.gone("#picker.page");
    // The files take a press beside the card, which closes it.
    host.wait("TreeItem \"Canvas\" selected");
    host.click("#infinite-canvas.dock.block");
    host.wait("#picker.page");
    host.type_text("check");
    host.run(&["settle"]);
    choose_type(&mut host, "Checklist");
    host.wait(CARD);
    host.close();
}
