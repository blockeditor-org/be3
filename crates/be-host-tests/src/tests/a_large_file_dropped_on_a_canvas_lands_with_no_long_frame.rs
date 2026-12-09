use super::*;

/// How large the dropped file is: far more than a frame could read and copy through the root's
/// and the canvas's memories while keeping its deadline.
const LARGE: usize = 32 << 20;

/// The longest a frame may take while the file is stored.
const LONGEST_FRAME_MS: f64 = 100.0;

#[test]
fn a_large_file_dropped_on_a_canvas_lands_with_no_long_frame() {
    // A file dropped from outside goes by an id, never its bytes: the root reads it a chunk at
    // a time off the frame's thread into the stack, which seals it as a part of the canvas's
    // block, and the canvas makes an image of that part, whose bytes stay in the store. The image
    // is a PNG of one pixel with 96 MiB after its end, which it ignores.
    let folder = std::env::temp_dir().join(format!("be3-large-dropped-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the file it drops");
    let file = folder.join("Large.png");
    let mut bytes = PNG.to_vec();
    bytes.resize(PNG.len() + LARGE, 0);
    std::fs::write(&file, &bytes).expect("the test writes the file it drops");
    drop(bytes);
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options {
        // The dropped image shows as a preview, a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    let before = cards(&mut host).len();
    let canvas = host.place("#infinite-canvas.canvas");
    let (x, y) = (canvas.0 + canvas.2 / 2.0, canvas.1 + canvas.3 / 2.0);

    host.run(&["frames"]);
    host.run(&["grab", &path]);
    host.run(&["drop", &format!("{x:.0},{y:.0}")]);
    host.run(&["settle"]);
    let frames = host.run(&["frames"]);
    assert_eq!(
        cards(&mut host).len(),
        before + 1,
        "the dropped file lands on the canvas as a card of its own"
    );
    let longest: f64 = frames
        .lines()
        .find_map(|line| line.strip_prefix("window: "))
        .and_then(|rest| rest.split("the longest ").nth(1))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|ms| ms.parse().ok())
        .unwrap_or_else(|| panic!("drive times the window's frames:\n{frames}"));
    assert!(
        longest <= LONGEST_FRAME_MS,
        "no frame waits on the dropped file: the longest took {longest} ms\n{frames}"
    );
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
