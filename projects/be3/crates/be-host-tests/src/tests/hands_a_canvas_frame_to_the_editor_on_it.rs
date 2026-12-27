use super::*;

#[test]
fn hands_a_canvas_frame_to_the_editor_on_it() {
    // The test makes a canvas with a pan and zoom editor on it; a press in the editor's card
    // focuses it, and the root shows it taking the canvas's frame: its own bars in place of the
    // canvas's, its content where the card was. Neither the press nor its Cards panel opening and
    // closing beside it moves or resizes it: the panel covers part of it, and closing the panel
    // uncovers it where it was.
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "1280x900"]);
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Pan and Zoom");
    let card = host.place("GenericContainer #infinite-canvas.entity.");
    let inside = format!("{:.0},{:.0}", card.0 + card.2 / 2.0, card.1 + card.3 * 0.6);
    host.run(&["settle"]);
    host.snapshot("be_root_shows_an_editor_on_a_canvas");
    host.run(&["click", &inside]);
    host.run(&["settle"]);
    host.snapshot("be_root_hands_a_canvas_frame_to_the_editor_on_it");
    // The Cards panel's close button, which the editor draws in the frame it took.
    host.click("#dock.sidebar.close");
    host.gone("#dock.sidebar.close");
    host.run(&["settle"]);
    host.snapshot("be_root_keeps_an_editor_in_place_as_its_panel_closes");
    host.close();
}
