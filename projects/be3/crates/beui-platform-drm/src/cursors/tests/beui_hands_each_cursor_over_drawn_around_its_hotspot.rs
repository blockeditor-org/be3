use beui::CursorIcon;
use beui_core::drawn_cursor;

/// What the runner hands this platform for an icon (`Renderer::cursor`, which the display's
/// renderer answers with `beui_host::native::cursor_pixels`): the icon drawn at the scale asked,
/// on a clear picture, its hotspot in the middle.
#[test]
fn beui_hands_each_cursor_over_drawn_around_its_hotspot() {
    let (device, queue) =
        be_lib_dmabuf::testing::vulkan_device(beui_host::native::open_vulkan_device);
    let lost = beui_host::native::Lost::default();
    let pixels = beui_host::native::cursor_pixels(&device, &queue, &lost, CursorIcon::Text, 2.0)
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
