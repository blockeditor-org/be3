use super::*;

/// A PNG of one red pixel.
const PNG: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The cards the canvas shows: each one's test id and where it is, as `x, y, width, height`.
fn cards(host: &mut HostTest) -> Vec<(String, [f32; 4])> {
    host.tree()
        .lines()
        .filter_map(|line| {
            let id = line.split('#').nth(1)?.split(' ').next()?;
            if !id.starts_with("infinite-canvas.entity.") {
                return None;
            }
            let (at, size) = line.split(" at ").nth(1)?.split_once(" size ")?;
            let (x, y) = at.split_once(',')?;
            let (width, height) = size.split_whitespace().next()?.split_once('x')?;
            let place = [x, y, width, height].map(|number| number.parse().unwrap_or(f32::NAN));
            Some((id.to_owned(), place))
        })
        .collect()
}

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
