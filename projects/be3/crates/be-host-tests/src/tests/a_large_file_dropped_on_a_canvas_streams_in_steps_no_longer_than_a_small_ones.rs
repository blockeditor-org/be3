use super::*;

/// How large the large file is: far more than a step could read and seal while the
/// stack's instance keeps answering, or than a wasm memory comfortably holds a few copies of.
const LARGE: usize = 32 << 20;

/// How large the small one is: a chunk at the store's largest (be-block-store's
/// `ChunkerConfig`), the most a step reads or seals at once, so its steps are the longest a
/// file's may be.
const SMALL: usize = 4 << 20;

/// How many times the CPU time of the small drop's longest step the large one's may take, the
/// stack's instance's: what varies from run to run, well under the eight times a step that held
/// the whole large file would take.
const STEP_FACTOR: f64 = 4.0;

/// The most the root's and the stack's linear memories may grow by as the large file lands: a
/// few chunks, where holding the file at once would grow them by all of it. The root's steps
/// are short either way (it relays a piece at a time), so its memory says what its time
/// cannot on a busy machine: that no message carried the file.
const RELAYED: u64 = (LARGE / 4) as u64;

/// The names `drive memory` gives the root's and the stack's instance's linear memories.
const ROOT: &str = "wasm";
const STACK: &str = "be3.stack";

/// How many times the large file's size the host's resident memory may grow by as it lands:
/// the image editor holds its payload once, in the buffer its read reserved, beside what it
/// decodes (about 27 MiB for the large file, where a payload copied again and a buffer grown by
/// doubling took 81).
const MEMORY_FACTOR: u64 = 2;

#[test]
fn a_large_file_dropped_on_a_canvas_streams_in_steps_no_longer_than_a_small_ones() {
    // A file dropped from outside goes by an id, never its bytes: the root reads it a chunk at
    // a time off the frame's thread into the stack, which seals it as a part of the canvas's
    // block; the canvas makes an image of that part, whose new block reseals it a chunk a step,
    // and the image editor reads it a piece at a time.
    lands_in_short_steps("dropped", |host, file, canvas| {
        host.run(&["grab", file]);
        host.run(&["drop", canvas]);
    });
}

/// Lands a file of one chunk of the store's largest, then one of `LARGE`, on a canvas with
/// `land` (handed the file's path and the canvas's middle), on a live clock: the stack's longest
/// step is that of a file of one chunk however large the file, and neither the stack nor the
/// root holds more than a few chunks of it. Each image is a PNG of one pixel with zeros after
/// its end, which it ignores, cut into chunks of the store's largest. `how` names how it lands.
pub(super) fn lands_in_short_steps(how: &str, land: impl Fn(&mut HostTest, &str, &str)) {
    let folder = std::env::temp_dir().join(format!("be3-large-{how}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the files it lands");
    let write = |name: &str, zeros: usize| {
        let file = folder.join(name);
        let mut bytes = PNG.to_vec();
        bytes.resize(PNG.len() + zeros, 0);
        std::fs::write(&file, bytes).expect("the test writes a file it lands");
        file.to_string_lossy().into_owned()
    };
    let small = write("Small.png", SMALL);
    let large = write("Large.png", LARGE);
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    // On a live clock, as a person's: each leg of a chunk's round trip must wake the next, or
    // the file waits on whatever frame comes next and the settle times out.
    host.run(&["clock", "run"]);
    let canvas = host.place("#infinite-canvas.canvas");
    let at = format!(
        "{:.0},{:.0}",
        canvas.0 + canvas.2 / 2.0,
        canvas.1 + canvas.3 / 2.0
    );
    let land_file = |host: &mut HostTest, file: &str| {
        let before = cards(host).len();
        host.run(&["frames"]);
        land(host, file, &at);
        host.run(&["settle"]);
        let frames = host.run(&["frames"]);
        assert_eq!(
            cards(host).len(),
            before + 1,
            "the {how} file lands on the canvas as a card of its own"
        );
        (longest(&frames, STACK), frames)
    };
    let (small_stack, small_frames) = land_file(&mut host, &small);
    let before = memory(&mut host);
    let (large_stack, large_frames) = land_file(&mut host, &large);
    let after = memory(&mut host);
    let grown = |name: &str| after(name).saturating_sub(before(name));
    let memory = host.run(&["memory"]);
    let measured = format!(
        "the small file's frames:\n{small_frames}the large file's:\n{large_frames}resident \
         memory grew {} MiB:\n{memory}",
        grown("resident") >> 20
    );
    assert!(
        large_stack <= small_stack * STEP_FACTOR,
        "the stack's instance's longest step stores a chunk, not the file: {large_stack} ms of \
         CPU time for the large file, {small_stack} ms for the small one\n{measured}"
    );
    for (what, name) in [("the root", ROOT), ("the stack's instance", STACK)] {
        assert!(
            grown(name) <= RELAYED,
            "{what} holds a few chunks of the file at most: its memory grew by {} MiB\n{measured}",
            grown(name) >> 20
        );
    }
    assert!(
        grown("resident") <= MEMORY_FACTOR * LARGE as u64,
        "the host holds a few copies of the file at most\n{measured}"
    );
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}

/// The longest step `name` ran in `frames` (drive's `frames`), in milliseconds of CPU time.
fn longest(frames: &str, name: &str) -> f64 {
    frames
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
        .and_then(|rest| rest.split("the longest ").nth(1))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|ms| ms.parse().ok())
        .unwrap_or_else(|| panic!("drive times {name}'s steps:\n{frames}"))
}

/// What drive's `memory` reads now: the bytes `name` holds, the host's `resident` memory or a
/// guest's linear memory, summed over the guests of that name.
fn memory(host: &mut HostTest) -> impl Fn(&str) -> u64 + use<> {
    let memory = host.run(&["memory"]);
    move |name| {
        let held: Vec<u64> = memory
            .lines()
            .filter_map(|line| {
                line.strip_prefix(name)?
                    .strip_prefix(' ')?
                    .trim()
                    .parse()
                    .ok()
            })
            .collect();
        assert!(
            !held.is_empty(),
            "drive reads the memory of {name}:\n{memory}"
        );
        held.iter().sum()
    }
}
