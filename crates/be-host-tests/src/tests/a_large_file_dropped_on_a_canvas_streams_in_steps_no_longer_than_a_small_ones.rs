use super::*;

/// How large the large dropped file is: far more than a step could read and seal while the
/// stack's instance keeps answering, or than a wasm memory comfortably holds a few copies of.
const LARGE: usize = 32 << 20;

/// How large the small one is: a chunk at the store's largest (be-block-store's
/// `ChunkerConfig`), the most a step reads or seals at once, so its steps are the longest a
/// drop's may be.
const SMALL: usize = 4 << 20;

/// How many times the small drop's longest step the large one's may take, the stack's
/// instance's and the root's: what varies from run to run on a busy machine, well under the
/// eight times a step that held the whole large file would take.
const STEP_FACTOR: f64 = 4.0;

/// Below this a step is short whatever the drop (the root's, which relays a piece at a time),
/// so the factor is not taken of less.
const SHORT_STEP_MS: f64 = 25.0;

/// How many times the large file's size the host's resident memory may grow by as it lands:
/// the image editor holds the bytes it decodes, and what carried them there a copy or two.
const MEMORY_FACTOR: u64 = 6;

#[test]
fn a_large_file_dropped_on_a_canvas_streams_in_steps_no_longer_than_a_small_ones() {
    // A file dropped from outside goes by an id, never its bytes: the root reads it a chunk at
    // a time off the frame's thread into the stack, which seals it as a part of the canvas's
    // block; the canvas makes an image of that part, whose new block reseals it a chunk a step,
    // and the image editor reads it a piece at a time. So the stack's and the root's longest
    // steps are those of a file of one chunk, however large the file. Each image is a PNG of
    // one pixel with zeros after its end, which it ignores, cut into chunks of the store's
    // largest.
    let folder = std::env::temp_dir().join(format!("be3-large-dropped-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the files it drops");
    let write = |name: &str, zeros: usize| {
        let file = folder.join(name);
        let mut bytes = PNG.to_vec();
        bytes.resize(PNG.len() + zeros, 0);
        std::fs::write(&file, bytes).expect("the test writes a file it drops");
        file
    };
    let small = write("Small.png", SMALL);
    let large = write("Large.png", LARGE);
    let mut host = HostTest::start(Options {
        // The dropped image shows as a preview, a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    // On a live clock, as a person's: each leg of a chunk's round trip must wake the next, or
    // the drop waits on whatever frame comes next and the settle times out.
    host.run(&["clock", "run"]);
    let canvas = host.place("#infinite-canvas.canvas");
    let at = format!(
        "{:.0},{:.0}",
        canvas.0 + canvas.2 / 2.0,
        canvas.1 + canvas.3 / 2.0
    );
    let drop_file = |host: &mut HostTest, file: &std::path::Path| {
        let before = cards(host).len();
        host.run(&["frames"]);
        host.run(&["grab", &file.to_string_lossy()]);
        host.run(&["drop", &at]);
        host.run(&["settle"]);
        let frames = host.run(&["frames"]);
        assert_eq!(
            cards(host).len(),
            before + 1,
            "the dropped file lands on the canvas as a card of its own"
        );
        let longest = |name| longest(&frames, name);
        (longest("be3.stack"), longest("root passes"), frames)
    };
    let (small_stack, small_root, small_frames) = drop_file(&mut host, &small);
    let before = resident(&mut host);
    let (large_stack, large_root, large_frames) = drop_file(&mut host, &large);
    let grown = resident(&mut host).saturating_sub(before);
    let memory = host.run(&["memory"]);
    let measured = format!(
        "the small file's frames:\n{small_frames}the large file's:\n{large_frames}resident \
         memory grew {} MiB:\n{memory}",
        grown >> 20
    );
    for (what, small, large) in [
        ("the stack's instance", small_stack, large_stack),
        ("the root", small_root, large_root),
    ] {
        assert!(
            large <= small.max(SHORT_STEP_MS) * STEP_FACTOR,
            "{what}'s longest step stores a chunk, not the file: {large} ms for the large \
             file, {small} ms for the small one\n{measured}"
        );
    }
    assert!(
        grown <= MEMORY_FACTOR * LARGE as u64,
        "the host holds a few copies of the file at most\n{measured}"
    );
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}

/// The longest step `name` ran in `frames` (drive's `frames`), in milliseconds.
fn longest(frames: &str, name: &str) -> f64 {
    frames
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
        .and_then(|rest| rest.split("the longest ").nth(1))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|ms| ms.parse().ok())
        .unwrap_or_else(|| panic!("drive times {name}'s steps:\n{frames}"))
}

/// The host's resident memory, in bytes (drive's `memory`).
fn resident(host: &mut HostTest) -> u64 {
    let memory = host.run(&["memory"]);
    memory
        .lines()
        .find_map(|line| line.strip_prefix("resident "))
        .and_then(|bytes| bytes.trim().parse().ok())
        .unwrap_or_else(|| panic!("drive reads the host's resident memory:\n{memory}"))
}
