use super::*;

/// The root keeps a tool bar of a canvas in a text where the person moved it, and the canvas shows
/// it there from the first frame it is entered in again.
#[test]
fn a_canvas_in_a_text_whose_tools_were_moved_shows_them_there_in_every_frame() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    let inside = add_a_canvas_to_a_text(&mut host);
    let (x, y, width, height) = host.place("Pane \"Canvas\"");
    let beside = format!("{:.0},{:.0}", x + width / 2.0, y + height + 200.0);
    host.click(&inside);
    host.wait("GenericContainer #infinite-canvas.dock at");
    host.run(&["settle"]);
    host.click("#infinite-canvas.dock.grip");
    host.click("#grip.dock.bar.over.left");
    host.run(&["settle"]);
    host.click(&beside);
    host.run(&["settle"]);
    has_its_tools_in_every_frame_as_it_is_entered(&mut host, &inside);
    let (_, _, width, height) = host.place("GenericContainer #infinite-canvas.dock at");
    assert!(height > width, "they stand on the left");
    host.close();
}
