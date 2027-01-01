use super::*;

const LINES: usize = 200;
/// How far the finger moves in each frame, in points, and how many frames it moves for.
const STEP: usize = 12;
const FRAMES: usize = 20;
/// How long a fade is, and the pixels a thumb covers at most.
const FADE: usize = 24;
const THUMB: usize = 1000;

/// What a scroll moved is copied, on whichever of its surface's textures the frame is drawn, so
/// a frame of it paints what comes into view, the fades at its two ends and the scrollbar's thumb,
/// in the app and through the host.
#[test]
fn a_fling_paints_only_the_strip_it_uncovers() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.become_a_phone("390x800");
    host.click("#text.surface");
    let text = (1..=LINES)
        .map(|line| format!("Line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    host.type_text(&text);
    host.key("Escape");
    host.run(&["settle"]);
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);
    let (left, top, width, height) = host.place("#text.surface");
    let at = |y: usize| {
        format!(
            "{:.0},{:.0}",
            left + width / 2.0,
            top + height * 0.3 + y as f32
        )
    };
    host.run(&["touch", "down", &at(0)]);
    // Past the distance a drag begins at, and the first frames, which draw each texture whole.
    for step in 1..=4 {
        host.run(&["touch", "move", &at(step * STEP)]);
        host.pause(17);
    }
    host.run(&["frames"]);
    let painted: Vec<usize> = (5..5 + FRAMES)
        .map(|step| {
            host.run(&["touch", "move", &at(step * STEP)]);
            host.pause(17);
            painted(&host.run(&["frames"]))
        })
        .collect();
    host.run(&["touch", "up"]);
    let expected = (STEP + 2 * FADE) * width as usize;
    assert!(
        painted
            .iter()
            .all(|painted| (expected..=expected + THUMB).contains(painted)),
        "each frame paints {expected} pixels and a thumb, and they painted {painted:?}"
    );
    host.close();
}

/// The pixels the apps painted, as `drive frames` tells.
pub(super) fn painted(frames: &str) -> usize {
    frames
        .lines()
        .filter_map(|line| {
            let (_, painted) = line.strip_suffix(" pixels painted")?.rsplit_once(", ")?;
            painted.parse::<usize>().ok()
        })
        .sum()
}
