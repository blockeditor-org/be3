use super::*;

#[test]
fn a_turned_screen_captures_its_picture_upright_without_the_pointer() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device, queue, FORMAT);
    let pointer = gpu.rgba(4, 12, &[255; 4 * 12 * 4]);
    let mut screen = Screen::new((WIDTH, HEIGHT), Rotation::Clockwise90);
    assert!(
        screen.capture(&gpu).is_none(),
        "a screen no window drew has no picture"
    );
    let shown = picture(&gpu, screen.picture(), RED);
    fill(&gpu, &shown, [0, 0, 4, 4], BLUE);
    screen.show(&gpu, &shown, &Changed::Everything);
    let frame = Frame {
        pointer: pos2(12.0, 20.0),
        sprite: Pointer::Sprite {
            sprite: &pointer,
            size: vec2(4.0, 12.0),
            hotspot: Vec2::ZERO,
        },
    };
    let (commands, _) = screen.draw(&gpu, &frame, &target(&gpu));
    gpu.queue().submit([commands]);

    let capture = screen.capture(&gpu).expect("a drawn screen reads back");

    assert_eq!((capture.width, capture.height), (HEIGHT, WIDTH));
    let at = |x: u32, y: u32| {
        let at = ((y * capture.width + x) * 4) as usize;
        <[u8; 4]>::try_from(&capture.rgba[at..at + 4]).unwrap()
    };
    assert_eq!(at(1, 1), [0, 0, 255, 255], "in RGBA, upright");
    assert_eq!(at(20, 28), [255, 0, 0, 255]);
    assert_eq!(at(13, 21), [255, 0, 0, 255], "the pointer is not in it");
}
