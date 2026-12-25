use be_wasm_painter_testing::{COLOR as PAINTED_COLOR, SIZE as PAINTED_SIZE};
use be_wasm_root_testing::{PAINTER_ORIGIN, ROOT_COLOR, SIZE};

use super::*;

/// The root that shows what a host owes any root (projects/be3/crates/be-wasm-root-testing).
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

fn near(colour: [u8; 3], drawn: [u8; 4]) -> bool {
    colour
        .iter()
        .zip(&drawn[..3])
        .all(|(shown, drawn)| shown.abs_diff(*drawn) <= 4)
}

/// The root's own surface and an app's screen it names by handle show in its window where it
/// places them, as the window's pixels read back.
#[test]
fn a_root_shows_its_own_surface_with_an_apps_screen_over_it() {
    let mut host = HostTest::root(
        ROOT,
        Options {
            // It reads what the host draws on the window's device.
            gpu: true,
            ..Options::default()
        },
    );
    host.run(&["settle"]);
    host.key("F8");
    host.run(&["settle"]);
    let (left, top) = PAINTER_ORIGIN;
    let (right, bottom) = (left + PAINTED_SIZE.0 as f32, top + PAINTED_SIZE.1 as f32);
    for (x, y, drawn) in [
        (left + 2.0, top + 2.0, PAINTED_COLOR),
        (right - 2.0, bottom - 2.0, PAINTED_COLOR),
        (left - 2.0, top - 2.0, ROOT_COLOR),
        (right + 2.0, bottom + 2.0, ROOT_COLOR),
    ] {
        let shown = at(&mut host, x, y);
        assert!(
            near(shown, drawn),
            "at ({x}, {y}) {drawn:?} shows: {shown:?}"
        );
    }
    let past = at(&mut host, SIZE.0 as f32 + 4.0, 4.0);
    assert!(
        !near(past, ROOT_COLOR),
        "past the root's surface the window shows its background: {past:?}"
    );
    host.close();
}
