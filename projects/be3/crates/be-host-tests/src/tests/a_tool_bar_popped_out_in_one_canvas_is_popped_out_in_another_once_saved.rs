use super::*;

const CANVAS_BAR: &str = "GenericContainer #infinite-canvas.dock at";
const PEN_CHOSEN: &str = "Button \"Pen\" toggled=True";

/// The two share no window: the second pops its own bar out once it hears the layout the first
/// saved for its kind of block.
#[test]
fn a_tool_bar_popped_out_in_one_canvas_is_popped_out_in_another_once_saved() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    start_adding_to_my_files(&mut host, "Canvas");
    host.type_text("Sketch");
    host.key("Enter");
    host.wait("TreeItem \"Sketch\"");
    host.wait("Tab \"Sketch\" selected");
    host.run(&["settle"]);
    let docked = host.place(CANVAS_BAR);
    let bar_at = |(x, y, width, height)| format!("{CANVAS_BAR} {x},{y} size {width}x{height}");

    host.click("#infinite-canvas.dock.grip");
    host.click("#grip.dock.bar.window");
    host.run(&["settle"]);
    let popped = host.place(CANVAS_BAR);
    assert_ne!(popped, docked, "the bar pops out into a window");
    host.click("#infinite-canvas.dock.tool.Pen");
    host.wait(PEN_CHOSEN);

    // The other canvas's page is as large, so the same place in it is the same on the screen.
    host.click("Tab \"Canvas\"");
    host.wait("Tab \"Canvas\" selected");
    host.wait(&bar_at(popped));
    host.run(&["settle"]);
    assert_eq!(
        host.count("#infinite-canvas.dock "),
        1,
        "the first canvas's window hides with its tab"
    );
    assert!(
        !host.shown(PEN_CHOSEN),
        "the window is the shown canvas's, with its own tool"
    );
    host.snapshot("a_tool_bar_popped_out_in_one_canvas_is_popped_out_in_another_once_saved");

    host.click("#infinite-canvas.dock.grip");
    host.click("#grip.dock.bar.over.bottom");
    host.wait(&bar_at(docked));
    host.click("Tab \"Sketch\"");
    host.wait("Tab \"Sketch\" selected");
    host.wait(PEN_CHOSEN);
    host.wait(&bar_at(docked));
    host.close();
}
