use super::*;

#[test]
fn shows_a_picker_a_canvas_places() {
    // The test opens a canvas; the
    // canvas's Block button opens its block picker: a popover the canvas anchors outside its
    // groups (`anchored-placement`), which the root shows over everything at the rect the canvas
    // gave it, with the picker the popover places in it, a dialog child the root opens in an app
    // of its own and sizes to the room it used. The picker takes the keyboard, as under
    // be-host: Down moves its highlight. A press outside closes it; opened again, Escape closes
    // it, and the canvas has the keyboard back, with nothing in it focused, as before the press
    // on the bar: R takes up its rectangle tool.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    // The root lays the canvas out where be-host did.
    let block = host.place("#infinite-canvas.dock.block");
    let block = format!(
        "{:.0},{:.0}",
        block.0 + block.2 / 2.0,
        block.1 + block.3 / 2.0
    );
    host.run(&["settle"]);
    host.run(&["click", &block]);
    host.run(&["settle"]);
    host.snapshot("be_root_shows_a_picker_a_canvas_places");
    host.key("Down");
    host.run(&["settle"]);
    host.snapshot("be_root_hands_the_keys_to_a_picker_a_canvas_places");
    host.run(&["click", "600,300"]);
    host.run(&["settle"]);
    host.snapshot("be_root_closes_a_picker_a_press_outside_dismisses");
    host.run(&["click", &block]);
    host.run(&["settle"]);
    host.key("Escape");
    host.run(&["settle"]);
    host.key("r");
    host.run(&["settle"]);
    host.snapshot("be_root_gives_the_keys_back_to_the_canvas_a_picker_closed");
    host.close();
}
