use be_sdk_root_testing::{
    OFFSCREEN_COLOR, OFFSCREEN_ORIGIN, OFFSCREEN_SIZE, OFFSCREEN_WINDOW, WINDOW_CLOSED,
};

use super::*;

/// The root built on be-sdk-root that embeds the triangle (projects/be3/crates/be-sdk-root-testing), staged as
/// an app.
const ROOT: &str = be_sdk_root_testing::ENTRY;

/// The window's width in points (`SIZE`).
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
    colour
        .iter()
        .zip(&OFFSCREEN_COLOR[..3])
        .all(|(shown, drawn)| shown.abs_diff(*drawn) <= 4)
}

/// An offscreen window the root opens (`WindowPlacement::Offscreen`) is drawn into a texture,
/// which a layer of its own window shows (`Surface::Offscreen`): the window's pixels read back
/// hold what the root drew into it, its fill and the triangle's screen, there and only while it
/// is open.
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
    let (width, height) = OFFSCREEN_SIZE;
    let middle = (left + width / 2.0, top + height / 2.0);
    let before = at(&mut host, middle.0, middle.1);
    assert!(
        !offscreen_colour(before),
        "nothing is drawn there yet: {before:?}"
    );

    host.key("shift+F11");
    host.run(&["settle"]);
    // Its fill where the triangle's screen is clear: its corners.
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
