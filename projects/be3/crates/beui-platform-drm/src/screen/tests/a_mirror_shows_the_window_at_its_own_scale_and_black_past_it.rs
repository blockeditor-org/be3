use super::*;

/// A mirror shows the picture drawn for another display, at the scale that fits all of it, so
/// it is told of a change where that lands on it.
#[test]
fn a_mirror_shows_the_window_at_its_own_scale_and_black_past_it() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device.clone(), queue.clone(), FORMAT);
    let mut mirror = Screen::new((WIDTH, HEIGHT), Rotation::Normal);
    // The display it mirrors is 12 points square, drawn at four pixels a point.
    mirror.rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(12.0, 12.0));
    mirror.scale = 2.0;
    let shown = picture(&gpu, (48, 48), RED);
    mirror.show(&gpu, &shown, &Changed::Everything);
    let target = target(&gpu);
    let (commands, _) = mirror.draw(&gpu, &unpointed(), &target);
    gpu.queue().submit([commands]);
    let pixels = read(&device, &queue, &target);
    assert_eq!(pixel(&pixels, 1, 1), RED);
    assert_eq!(pixel(&pixels, 22, 22), RED, "all of the window shows");
    assert_eq!(pixel(&pixels, 26, 12), BLACK, "and nothing past it");

    fill(&gpu, &shown, [16, 16, 8, 8], BLUE);
    mirror.show(&gpu, &shown, &Changed::Parts(vec![[16, 16, 8, 8]]));
    let (commands, damage) = mirror.draw(&gpu, &unpointed(), &target);
    gpu.queue().submit([commands]);
    let damage = damage.expect("a frame that changes a part names that part");
    let square = Rectangle::<i32, Physical>::new((8, 8).into(), (4, 4).into());
    assert!(
        damage.iter().any(|rect| rect.contains_rect(square)),
        "the damage is where the square shows on the mirror: {damage:?}"
    );
    assert!(
        damage.iter().all(|rect| rect.size.w * rect.size.h <= 64),
        "and little else: {damage:?}"
    );
    let pixels = read(&device, &queue, &target);
    assert_eq!(pixel(&pixels, 10, 10), BLUE);
}
