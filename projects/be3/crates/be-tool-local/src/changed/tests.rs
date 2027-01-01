use beui_paint_snapshot::{BrowserSnapshot, Frame, Snapshot};

use super::*;
mod only_the_frames_that_changed_are_drawn;
mod only_what_a_painting_was_may_fail_to_draw;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn native(frames: &[[u8; 4]]) -> Vec<u8> {
    let frame = |background| Frame {
        size: [2, 2],
        pixels_per_point: 1.0,
        background,
        primitives: Vec::new(),
    };
    let mut snapshot = Snapshot::of(frame(frames[0]), Default::default());
    snapshot.frames = frames.iter().copied().map(frame).collect();
    snapshot.encode().unwrap()
}

/// Draws `was` and `is` and gives how many frames that was with the names of the images.
fn drawn(
    name: &str,
    was: &[u8],
    is: &[u8],
    only: Option<usize>,
) -> (Result<usize, String>, Vec<String>) {
    let root = std::env::temp_dir().join(format!("be3-changed-{name}-{}", std::process::id()));
    let images = root.join("images");
    fs::create_dir_all(&images).unwrap();
    let (before, after) = (root.join("before.paint"), root.join("after.paint"));
    fs::write(&before, was).unwrap();
    fs::write(&after, is).unwrap();
    let count = draw_files(name, &before, &after, only, &images, || None);
    let listed = fs::read_dir(&images).unwrap();
    let mut names: Vec<String> = listed
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    fs::remove_dir_all(root).unwrap();
    (count, names)
}
