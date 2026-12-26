use super::*;

const WHITE: [u8; 4] = [255, 255, 255, 255];

#[test]
fn each_screen_shows_its_own_window_at_its_own_scale() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device.clone(), queue.clone(), FORMAT);
    // White but for a clear first column, so the pointer starts a point past where it is.
    let pixels: Vec<u8> = (0..4 * 12)
        .flat_map(|at| match at % 4 {
            0 => [0; 4],
            _ => [255; 4],
        })
        .collect();
    let pointer = gpu.rgba(4, 12, &pixels);
    let mut left = Screen::new((WIDTH, HEIGHT), Rotation::Normal);
    left.rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(32.0, 24.0));
    let mut right = Screen::new((WIDTH, HEIGHT), Rotation::Normal);
    right.scale = 2.0;
    right.rect = Rect::from_min_size(pos2(32.0, 0.0), vec2(16.0, 12.0));
    left.show(
        &gpu,
        &picture(&gpu, (WIDTH, HEIGHT), RED),
        &Changed::Everything,
    );
    right.show(
        &gpu,
        &picture(&gpu, (WIDTH, HEIGHT), BLUE),
        &Changed::Everything,
    );
    let frame = Frame {
        pointer: pos2(42.0, 1.0),
        sprite: Pointer::Sprite {
            sprite: &pointer,
            size: vec2(4.0, 12.0),
            hotspot: Vec2::ZERO,
        },
    };

    let (left_target, right_target) = (target(&gpu), target(&gpu));
    let drawn = [
        left.draw(&gpu, &frame, &left_target).0,
        right.draw(&gpu, &frame, &right_target).0,
    ];
    gpu.queue().submit(drawn);
    let (left_pixels, right_pixels) = (
        read(&device, &queue, &left_target),
        read(&device, &queue, &right_target),
    );

    assert_eq!(pixel(&left_pixels, 10, 20), RED);
    assert_eq!(pixel(&right_pixels, 12, 20), BLUE);
    assert_eq!(
        pixel(&right_pixels, 24, 18),
        WHITE,
        "the pointer is drawn on the screen it is over, at that screen's scale"
    );
    assert_eq!(pixel(&left_pixels, 10, 3), RED, "and nowhere else");
    assert!(!left.dirty() && !right.dirty());

    left.clear();
    let (commands, damage) = left.draw(&gpu, &frame, &left_target);
    gpu.queue().submit([commands]);
    assert_eq!(damage, None);
    assert_eq!(
        pixel(&read(&device, &queue, &left_target), 10, 20),
        BLACK,
        "a screen whose window went shows nothing"
    );
}
