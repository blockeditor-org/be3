use beui_core::drawn_cursor;

use super::*;

/// What a platform without cursors of its own is handed for an icon.
#[test]
fn each_cursor_is_drawn_around_its_hotspot_on_a_clear_picture() {
    let (device, queue) =
        be_lib_dmabuf::testing::vulkan_device(beui_renderer_wgpu::present::open_vulkan_device);
    let lost = Lost::default();
    let pixels = cursor_pixels(&device, &queue, &lost, CursorIcon::Text, 2.0)
        .expect("the GPU hands the picture back");
    let side = (drawn_cursor::EXTENT * 2.0).ceil() as u32;
    assert_eq!((pixels.width, pixels.height), (side, side));
    let middle = drawn_cursor::EXTENT.round() as u32;
    assert_eq!(pixels.hotspot, (middle, middle));
    let alpha = |x: u32, y: u32| pixels.rgba[((y * side + x) * 4 + 3) as usize];
    assert_eq!(alpha(0, 0), 0, "the picture is clear around the icon");
    assert_eq!(alpha(side - 1, side - 1), 0);
    assert_eq!(
        alpha(middle, middle),
        255,
        "the text cursor's bar is solid at its hotspot"
    );
}
