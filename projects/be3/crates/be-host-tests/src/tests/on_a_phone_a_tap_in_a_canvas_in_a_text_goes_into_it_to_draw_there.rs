use super::*;

/// The canvas a text shows is a card under its link. A finger's tap or long press in it leaves the
/// text's caret where it is and gives the canvas the frame, with its tools: what is drawn then is in
/// the canvas. So does the next one, once a press in the text left the canvas.
#[test]
fn on_a_phone_a_tap_in_a_canvas_in_a_text_goes_into_it_to_draw_there() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("411x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.pause(600);
    let text = kind_of_block(&mut host, "Text");
    tap(&mut host, &text);
    host.pause(600);
    host.wait("MultilineTextInput focused");
    tap(&mut host, "MultilineTextInput");
    host.type_text("above\n");
    tap(&mut host, "#text.insert-block");
    host.pause(600);
    let canvas = kind_of_block(&mut host, "Canvas");
    tap(&mut host, &canvas);
    host.pause(600);
    host.wait("Pane \"Canvas\"");
    // Opened anew, nothing of it has been pressed.
    tap(&mut host, "#dock.back");
    host.pause(600);
    tap(&mut host, "TreeItem \"above\" description=\"Text\"");
    host.pause(600);
    host.wait("Pane \"Canvas\"");
    host.run(&["settle"]);

    let (x, y, width, height) = host.place("Pane \"Canvas\"");
    let inside = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
    host.run(&["touch", "down", &format!("0={inside}")]);
    host.pause(700);
    host.run(&["touch", "up"]);
    host.pause(600);
    host.wait("#infinite-canvas.dock.tool.Rectangle");
    tap(&mut host, "#infinite-canvas.dock.tool.Rectangle");
    host.pause(600);
    let from = format!("{:.0},{:.0}", x + width * 0.3, y + height * 0.4);
    let to = format!("{:.0},{:.0}", x + width * 0.6, y + height * 0.7);
    host.run(&["touch", "down", &format!("0={from}")]);
    host.run(&["touch", "move", &format!("0={to}")]);
    host.run(&["touch", "up"]);
    host.pause(600);
    host.wait("GenericContainer #infinite-canvas.entity.");
    assert_eq!(
        host.place("GenericContainer #infinite-canvas.canvas"),
        (x, y, width, height),
        "its card stays as it was while it is drawn in"
    );
    host.snapshot("on_a_phone_a_canvas_in_a_text_shows_what_is_drawn_in_it_whole");

    let below = format!("{:.0},{:.0}", x + width / 2.0, y + height + 200.0);
    tap(&mut host, &below);
    host.pause(600);
    host.gone("#infinite-canvas.dock.tool.Rectangle");
    host.snapshot("on_a_phone_a_canvas_in_a_text_closes_in_on_its_drawing_once_left");

    let (x, y, width, height) = host.place("GenericContainer #infinite-canvas.canvas");
    let inside = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
    host.run(&["touch", "down", &format!("0={inside}")]);
    host.pause(45);
    host.run(&["touch", "up"]);
    host.pause(600);
    host.wait("#infinite-canvas.dock.tool.Rectangle");
    host.close();
}
