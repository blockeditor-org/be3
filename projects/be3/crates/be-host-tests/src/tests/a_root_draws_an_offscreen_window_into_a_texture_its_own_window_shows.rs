use be_wasm_painter_testing::{COLOR as PAINTED_COLOR, SIZE as PAINTED_SIZE};
use be_wasm_root_testing::{
    OFFSCREEN_COLOR, OFFSCREEN_ORIGIN, OFFSCREEN_SIZE, OFFSCREEN_WINDOW, PAINTER_ORIGIN,
    ROOT_COLOR, SIZE, WINDOW_CLOSED,
};

use super::*;

/// The root that shows what a host owes any root (projects/be3/crates/be-wasm-root-testing), staged
/// as an app.
const ROOT: &str = be_wasm_root_testing::ENTRY;

/// The window's width in points .
const WIDTH: f32 = 1100.0;

/// The colour the host's window shows at `x`, `y` points, as read back from its pixels.
fn at(host: &mut HostTest, x: f32, y: f32) -> [u8; 3] {
    let (width, height, rgba) = host.shot();
    let scale = width as f32 / WIDTH;
    let (x, y) = ((x * scale) as u32, (y * scale) as u32);
    assert!(x < width && y < height, "({x}, {y}) is in the shot");
    let start = ((y * width + x) * 4) as usize;
    [rgba[start], rgba[start + 1], rgba[start + 2]]
}

fn offscreen_colour(colour: [u8; 3]) -> bool {
    near(colour, OFFSCREEN_COLOR)
}

fn near(colour: [u8; 3], drawn: [u8; 4]) -> bool {
    colour
        .iter()
        .zip(&drawn[..3])
        .all(|(shown, drawn)| shown.abs_diff(*drawn) <= 4)
}

/// Checks that the painter's surface shows at its place in a window whose top left is at `left`,
/// `top`, its opposite corners holding what it drew, and that just outside them `around` shows.
fn shows_the_painter(host: &mut HostTest, (left, top): (f32, f32), around: [u8; 4]) {
    let (left, top) = (left + PAINTER_ORIGIN.0, top + PAINTER_ORIGIN.1);
    let (right, bottom) = (left + PAINTED_SIZE.0 as f32, top + PAINTED_SIZE.1 as f32);
    for (x, y, drawn) in [
        (left + 2.0, top + 2.0, PAINTED_COLOR),
        (right - 2.0, bottom - 2.0, PAINTED_COLOR),
        (left - 2.0, top - 2.0, around),
        (right + 2.0, bottom + 2.0, around),
    ] {
        let shown = at(host, x, y);
        assert!(
            near(shown, drawn),
            "at ({x}, {y}) {drawn:?} shows: {shown:?}"
        );
    }
}

/// An offscreen window the root opens (`WindowPlacement::Offscreen`) is drawn into a texture,
/// which a layer of its own window shows (`Surface::Offscreen`): the window's pixels read back
/// hold what the root drew into it, there and only while it is open. The root's own surface and
/// an app's screen it names by handle show in the window where it places them, and the app's
/// screen inside the offscreen window's texture too.
#[test]
fn a_root_draws_an_offscreen_window_into_a_texture_its_own_window_shows() {
    let mut host = HostTest::root(
        ROOT,
        Options {
            // It reads what the host draws on the window's device.
            gpu: true,
            ..Options::default()
        },
    );
    host.run(&["settle"]);
    let (left, top) = OFFSCREEN_ORIGIN;
    let (width, height) = (OFFSCREEN_SIZE.0 as f32, OFFSCREEN_SIZE.1 as f32);
    let middle = (left + width / 2.0, top + height / 2.0);
    let before = at(&mut host, middle.0, middle.1);
    assert!(
        !offscreen_colour(before),
        "nothing is drawn there yet: {before:?}"
    );

    host.key("shift+F11");
    host.run(&["settle"]);
    // Its corners.
    for (x, y) in [
        (left + 2.0, top + 2.0),
        (left + width - 2.0, top + height - 2.0),
    ] {
        let shown = at(&mut host, x, y);
        assert!(
            offscreen_colour(shown),
            "the root's window shows its offscreen window's texture at ({x}, {y}): {shown:?}"
        );
    }
    let past = at(&mut host, left + width + 4.0, middle.1);
    assert!(
        !offscreen_colour(past),
        "and only where its layer is: {past:?}"
    );

    host.key("F8");
    host.run(&["settle"]);
    shows_the_painter(&mut host, (0.0, 0.0), ROOT_COLOR);
    let past = at(&mut host, SIZE.0 as f32 + 4.0, 4.0);
    assert!(
        !near(past, ROOT_COLOR),
        "past the root's surface the window shows its background: {past:?}"
    );
    shows_the_painter(&mut host, OFFSCREEN_ORIGIN, OFFSCREEN_COLOR);

    host.key("shift+F11");
    host.run(&["settle"]);
    host.wait(&format!("{WINDOW_CLOSED}{OFFSCREEN_WINDOW}"));
    let after = at(&mut host, middle.0, middle.1);
    assert!(
        !offscreen_colour(after),
        "closed, it shows no more: {after:?}"
    );
    host.close();
}
