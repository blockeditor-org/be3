use super::*;

/// Drops the image at `path` at `at` on the canvas: the card it makes, by where it starts up
/// and left of the drop (`offset`) and its size.
fn drop_at(host: &mut HostTest, path: &str, (x, y): (f32, f32)) -> ((f32, f32), (f32, f32)) {
    let before: Vec<String> = cards(host).into_iter().map(|(id, _)| id).collect();
    host.run(&["grab", path]);
    host.run(&["drop", &format!("{x:.0},{y:.0}")]);
    host.run(&["settle"]);
    let added: Vec<[f32; 4]> = cards(host)
        .into_iter()
        .filter(|(id, _)| !before.contains(id))
        .map(|(_, place)| place)
        .collect();
    let [[left, top, width, height]] = added[..] else {
        panic!("the dropped image lands on the canvas as a card of its own: {added:?}");
    };
    ((x - left, y - top), (width, height))
}

#[test]
fn a_file_dropped_on_a_zoomed_canvas_lands_where_it_was_dropped() {
    // A canvas in a tab's body places a file dropped on it through the camera that shows that
    // body: zoomed in, the card it makes is larger and starts further from the drop, both by
    // the zoom, so it is centred on the same point of the world under the pointer.
    let folder = std::env::temp_dir().join(format!("be3-zoom-dropped-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it drops");
    let file = folder.join("Red.png");
    std::fs::write(&file, PNG).expect("the test writes the image it drops");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options {
        // The dropped image shows as a preview, a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    let canvas = host.place("#infinite-canvas.canvas");
    let at = |x: f32, y: f32| (canvas.0 + canvas.2 * x, canvas.1 + canvas.3 * y);
    let (offset, size) = drop_at(&mut host, &path, at(0.7, 0.7));

    let middle = at(0.5, 0.5);
    host.run(&["keydown", "ctrl"]);
    host.run(&["wheel", &format!("{:.0},{:.0}", middle.0, middle.1), "-3"]);
    host.run(&["keyup", "ctrl"]);
    host.run(&["settle"]);
    let (zoomed_offset, zoomed_size) = drop_at(&mut host, &path, at(0.3, 0.3));
    let zoom = zoomed_size.0 / size.0;
    assert!(
        zoom > 1.1,
        "the canvas zoomed in: {size:?} to {zoomed_size:?}"
    );
    for (before, after) in [(offset.0, zoomed_offset.0), (offset.1, zoomed_offset.1)] {
        assert!(
            (after - before * zoom).abs() <= 3.0,
            "the card starts as far from the drop as the zoom says ({zoom}): {offset:?} unzoomed, \
             {zoomed_offset:?} zoomed"
        );
    }
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
