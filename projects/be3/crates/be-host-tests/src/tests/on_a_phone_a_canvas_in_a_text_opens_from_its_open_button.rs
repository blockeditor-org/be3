use super::*;

/// The canvas a text shows is a card with a picture of it. A finger's tap selects it, and its Open
/// button opens it, to draw there. Back in the text, the card shows what was drawn.
#[test]
fn on_a_phone_a_canvas_in_a_text_opens_from_its_open_button() {
    let mut host = HostTest::start(Options {
        // A preview's picture is a texture.
        gpu: true,
        ..Options::default()
    });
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
    host.wait("#text.embed.0");
    // Opened anew, nothing of it has been pressed.
    tap(&mut host, "#dock.back");
    host.pause(600);
    tap(&mut host, "TreeItem \"above\" description=\"Text\"");
    host.pause(600);
    host.wait("#text.embed.0");
    host.run(&["settle"]);

    tap(&mut host, "#text.embed.0");
    host.pause(600);
    host.wait("#text.surface");
    tap(&mut host, "#text.embed.0.open");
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
    host.close();
}
