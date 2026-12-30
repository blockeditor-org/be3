use super::a_fling_paints_only_the_strip_it_uncovers::painted;
use super::*;

/// How far the finger moves in each frame, in points, and how many frames it moves for.
const STEP: usize = 6;
const FRAMES: usize = 12;
/// What of the list a frame uncovers, its two fades, and its scrollbar.
const STRIP: usize = (STEP + 2 * 24) * 374 + 3000;

/// An app's sheet is a layer of its own, whose list is copied as one in a page is.
#[test]
fn a_list_flung_in_an_apps_sheet_paints_only_the_strip_it_uncovers() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    host.become_a_phone("390x320");
    host.run(&["tap", "#dock.pin.child.file-tree.new"]);
    host.run(&["wait", "#sheet.handle"]);
    // It slides up on the clock, which `settle` does not wait for.
    host.pause(1000);
    host.run(&["settle"]);
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);
    let at = |y: usize| format!("195,{}", 220 - y);
    host.run(&["touch", "down", &at(0)]);
    // Past the distance a drag begins at, and the first frames, which draw each texture whole.
    for step in 1..=8 {
        host.run(&["touch", "move", &at(step * STEP)]);
        host.pause(17);
    }
    host.run(&["frames"]);
    let painted: Vec<usize> = (9..9 + FRAMES)
        .map(|step| {
            host.run(&["touch", "move", &at(step * STEP)]);
            host.pause(17);
            painted(&host.run(&["frames"]))
        })
        .collect();
    host.run(&["touch", "up"]);
    assert!(
        painted.iter().all(|painted| (1..=STRIP).contains(painted)),
        "each frame paints at most {STRIP} pixels, and they painted {painted:?}"
    );
    host.close();
}
