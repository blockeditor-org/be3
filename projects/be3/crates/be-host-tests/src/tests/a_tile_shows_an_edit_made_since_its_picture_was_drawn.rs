use super::*;

/// A tile's picture is drawn again once its block's head moves: for a tab closed as soon as it was
/// edited, whose edit is sealed only as it closes, and for an edit another device makes while the
/// tile shows.
#[test]
fn a_tile_shows_an_edit_made_since_its_picture_was_drawn() {
    let server = server();
    let mut host = HostTest::drawn_device(&server.account("Dev"));
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    draw(&mut host, "Rectangle", (0.2, 0.2), (0.4, 0.5));
    host.run(&["settle"]);
    host.click("#file-tree.files > TreeItem \"My files\"");
    files_arranged(&mut host, "display.large-icons");
    host.run(&["settle"]);

    host.click("Tab \"Canvas\"");
    host.wait("#infinite-canvas.canvas");
    draw(&mut host, "Ellipse", (0.55, 0.4), (0.8, 0.7));
    host.run(&["--no-settle", "click", "Button \"Close tab\""]);
    host.gone("#infinite-canvas.canvas");
    host.synced();
    host.run(&["settle"]);
    host.snapshot("a_tile_shows_an_edit_its_tab_closed_on");

    let mut other = host.another_device();
    other.wait("TreeItem \"Canvas\"");
    other.double_click("#file-tree.files > TreeItem \"Canvas\"");
    other.wait("#infinite-canvas.canvas");
    draw(&mut other, "Rectangle", (0.1, 0.7), (0.3, 0.9));
    other.click("Button \"Close tab\"");
    // The clock stands still: without this the click is one more of the double click above.
    other.pause(400);
    // Named after the edit, so whoever shows the name has heard of the edit.
    other.click("#file-tree.files > TreeItem \"Canvas\"");
    other.key("F2");
    other.wait("TextInput \"Name\"");
    other.key("ctrl+a");
    other.type_text("Edited");
    other.key("Enter");
    host.wait("ListBoxOption \"Edited\"");
    host.run(&["settle"]);
    host.snapshot("a_tile_shows_an_edit_another_device_made");
    other.close();
    host.close();
}

/// Draws `tool`'s shape across the canvas open, from and to parts of it.
fn draw(host: &mut HostTest, tool: &str, from: (f32, f32), to: (f32, f32)) {
    let stage = host.place("#infinite-canvas.canvas");
    let at =
        |(x, y): (f32, f32)| format!("{:.0},{:.0}", stage.0 + stage.2 * x, stage.1 + stage.3 * y);
    host.click(&format!("#infinite-canvas.dock.tool.{tool}"));
    host.run(&["--no-settle", "drag", &at(from), &at(to)]);
}
