use super::*;

const LAYER: &str = "GenericContainer #infinite-canvas.entity.";

#[test]
fn a_raster_drawing_picked_in_new_is_painted_on_at_once() {
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    choose_type(&mut host, "Raster drawing");
    host.wait("TextInput \"Name\" value=\"Canvas\" focused");
    host.key("Enter");
    host.wait(LAYER);
    host.run(&["settle"]);
    let layer = host.place(LAYER);
    let at = |x: f32, y: f32| format!("{:.0},{:.0}", layer.0 + layer.2 * x, layer.1 + layer.3 * y);
    host.run(&["drag", &at(0.25, 0.25), &at(0.75, 0.5)]);
    host.synced();
    assert_eq!(host.count(LAYER), 1, "it paints on the layer it has");
    assert_eq!(host.place(LAYER), layer);
    host.snapshot("a_raster_drawing_picked_in_new_is_painted_on_at_once");

    host.click("Button \"Close tab\"");
    host.gone("#infinite-canvas.dock");
    host.click("#file-tree.files > TreeItem \"Canvas\"");
    host.wait(LAYER);
    host.run(&["settle"]);
    assert_eq!(host.place(LAYER), layer, "it opens again as it was seen");
    host.close();
}
