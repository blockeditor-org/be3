use super::*;

/// Enlarged, a pixel of the picture blends into those beside it, which are many of the panel's.
#[test]
fn a_mirror_larger_than_its_window_is_told_as_far_as_a_change_blends() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device.clone(), queue.clone(), FORMAT);
    // The display it mirrors is 4 by 3 pixels, each eight of the mirror's across.
    let mut mirror = Screen::new((WIDTH, HEIGHT), Rotation::Normal);
    mirror.rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(4.0, 3.0));
    mirror.scale = 8.0;
    let shown = picture(&gpu, (4, 3), RED);
    let target = target(&gpu);
    let mut draw = |changed: &Changed| {
        mirror.show(&gpu, &shown, changed);
        let (commands, damage) = mirror.draw(&gpu, &unpointed(), &target);
        gpu.queue().submit([commands]);
        (read(&device, &queue, &target), damage)
    };
    let (before, _) = draw(&Changed::Everything);
    fill(&gpu, &shown, [0, 0, 1, 1], BLUE);
    let (after, damage) = draw(&Changed::Parts(vec![[0, 0, 1, 1]]));
    let damage = damage.expect("a frame that changes a part names that part");
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let told = damage
                .iter()
                .any(|rect| rect.contains((x as i32, y as i32)));
            assert!(
                told || pixel(&before, x, y) == pixel(&after, x, y),
                "({x}, {y}) changed beyond {damage:?}"
            );
        }
    }
    assert_ne!(
        pixel(&before, 10, 1),
        pixel(&after, 10, 1),
        "the change blends past the panel pixel beside it"
    );
}
