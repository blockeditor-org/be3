use super::*;

/// A text shows a canvas as a picture of it. A finger's tap selects it, which leaves it where it is,
/// and Open in the text's toolbar opens it, to draw there. Back in the text, it shows what was drawn.
#[test]
fn on_a_phone_a_canvas_in_a_text_opens_from_the_toolbar() {
    let mut host = HostTest::start(Options {
        // A preview's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    host.become_a_phone("411x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.page");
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
    host.wait("#text.embed.0");
    // Opened anew, nothing of it has been pressed.
    tap(&mut host, "#dock.back");
    host.pause(600);
    goes_into(&mut host, "My files");
    tap(&mut host, "TreeItem \"above\" description=\"Text\"");
    host.pause(600);
    host.wait("#text.embed.0");
    host.run(&["settle"]);

    let placed = host.place("#text.embed.0");
    tap(&mut host, "#text.embed.0");
    host.pause(600);
    host.wait("Button \"Open\"");
    assert_eq!(host.place("#text.embed.0"), placed);
    tap(&mut host, "Button \"Open\"");
    host.pause(600);
    host.wait("#infinite-canvas.dock.tool.Rectangle");
    tap(&mut host, "#infinite-canvas.dock.tool.Rectangle");
    host.pause(600);
    let (x, y, width, height) = host.place("GenericContainer #infinite-canvas.canvas");
    let from = format!("{:.0},{:.0}", x + width * 0.3, y + height * 0.4);
    let to = format!("{:.0},{:.0}", x + width * 0.6, y + height * 0.5);
    host.run(&["touch", "down", &format!("0={from}")]);
    host.run(&["touch", "move", &format!("0={to}")]);
    host.run(&["touch", "up"]);
    host.pause(600);
    host.wait("GenericContainer #infinite-canvas.entity.");
    host.synced();
    tap(&mut host, "#dock.back");
    host.pause(600);
    host.wait("#text.embed.0");
    host.run(&["settle"]);
    host.snapshot("on_a_phone_a_canvas_in_a_text_shows_what_was_drawn_in_it");
    tap(&mut host, "#text.embed.0");
    host.pause(600);
    host.wait("Button \"Open\"");
    host.run(&["settle"]);
    host.snapshot("on_a_phone_a_canvas_in_a_text_is_selected");
    host.close();
}
