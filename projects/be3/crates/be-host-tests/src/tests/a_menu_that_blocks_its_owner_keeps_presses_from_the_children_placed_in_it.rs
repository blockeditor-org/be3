use super::*;

#[test]
fn a_menu_that_blocks_its_owner_keeps_presses_from_the_children_placed_in_it() {
    // A canvas's menu blocks the canvas (`anchored-placement.blocks-owner`), as be-host's own
    // UI covers the view and its children while it is open: a press on the checklist placed on
    // the canvas closes the menu and reaches nothing under it. Closed, the checklist takes the
    // next press.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Checklist");
    host.wait("#checklist.add");
    host.run(&["settle"]);
    let (x, y, width, height) = host.place("Pane \"Canvas\"");
    host.run(&[
        "click",
        &format!("{:.0},{:.0}", x + width - 40.0, y + height - 40.0),
        "right",
    ]);
    host.wait("#infinite-canvas.menu.canvas.add");
    host.click("#checklist.draft");
    host.gone("#infinite-canvas.menu.canvas.add");
    host.run(&["settle"]);
    assert!(
        !host
            .tree()
            .contains("TextInput \"New checklist item\" focused"),
        "the press that closed the menu reached nothing under it"
    );
    host.click("#checklist.draft");
    host.wait("TextInput \"New checklist item\" focused");
    host.close();
}
