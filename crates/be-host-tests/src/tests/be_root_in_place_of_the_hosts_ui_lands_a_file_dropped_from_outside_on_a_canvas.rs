use super::*;

/// Drags the file at `path` over the window from outside it and drops it on the canvas: one card
/// more shows the image. The canvas adds a card of its default size centred where the file was
/// dropped, which then takes the image's size from its top left corner, so the corner it answers
/// lies up and left of the drop, by at most half that default size.
fn drop_on_canvas(host: &mut HostTest, path: &str) -> (f32, f32) {
    let before: Vec<String> = cards(host).into_iter().map(|(id, _)| id).collect();
    let canvas = host.place("#infinite-canvas.canvas");
    let (x, y) = (canvas.0 + canvas.2 / 2.0, canvas.1 + canvas.3 / 2.0);
    host.run(&["grab", path]);
    host.run(&["drop", &format!("{x:.0},{y:.0}")]);
    host.run(&["settle"]);
    let added: Vec<[f32; 4]> = cards(host)
        .into_iter()
        .filter(|(id, _)| !before.contains(id))
        .map(|(_, place)| place)
        .collect();
    let [[left, top, ..]] = added[..] else {
        panic!("the dropped image lands on the canvas as a card of its own: {added:?}");
    };
    let (right, down) = (x - left, y - top);
    assert!(
        right > 0.0 && right <= 150.0 && down > 0.0 && down <= 150.0,
        "the card starts up and left of where the image was dropped, {x:.0},{y:.0}: at \
         {left},{top}"
    );
    (left, top)
}

#[test]
fn be_root_in_place_of_the_hosts_ui_lands_a_file_dropped_from_outside_on_a_canvas() {
    // An image dragged over the window from a file manager and dropped on a canvas lands on it,
    // under the root, which takes files dragged
    // over its host's window (`input.drag-files`) to the view under the pointer that takes a
    // drag, as it carries a block, and the canvas, shown in a tab's body, hears them there.
    // Named the same every run, as the card the canvas makes of it shows its name.
    let folder = std::env::temp_dir().join(format!("be3-dropped-{}", std::process::id()));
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
    let first = drop_on_canvas(&mut host, &path);
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    let second = drop_on_canvas(&mut host, &path);
    assert!(
        (first.0 - second.0).abs() <= 1.0 && (first.1 - second.1).abs() <= 1.0,
        "a second image dropped at the same point lands where the first did: {first:?}, {second:?}"
    );
    host.snapshot("be_root_lands_a_file_dropped_from_outside_on_a_canvas");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
