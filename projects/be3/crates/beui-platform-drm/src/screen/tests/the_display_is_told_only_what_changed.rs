use super::*;

#[test]
fn the_display_is_told_only_what_changed() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device, queue, FORMAT);
    let mut screen = Screen::new((WIDTH, HEIGHT), Rotation::Normal);
    let target = target(&gpu);
    let shown = picture(&gpu, (WIDTH, HEIGHT), RED);
    screen.show(&gpu, &shown, &Changed::Everything);
    let (commands, damage) = screen.draw(&gpu, &unpointed(), &target);
    gpu.queue().submit([commands]);
    assert_eq!(damage, None, "the first frame changes the whole screen");
    assert!(!screen.dirty(), "nothing is left to draw");

    // Two frames of the program before the display is free to show one.
    screen.show(&gpu, &shown, &Changed::Parts(vec![[20, 10, 4, 4]]));
    screen.show(&gpu, &shown, &Changed::Parts(vec![[2, 2, 3, 1]]));
    let (commands, damage) = screen.draw(&gpu, &unpointed(), &target);
    gpu.queue().submit([commands]);
    let part = |x, y, width, height| {
        Rectangle::<i32, Physical>::new((x, y).into(), (width, height).into())
    };
    assert_eq!(
        damage,
        Some(vec![part(20, 10, 4, 4), part(2, 2, 3, 1)]),
        "what each changed, and no more"
    );

    screen.show(
        &gpu,
        &picture(&gpu, (WIDTH, HEIGHT), BLUE),
        &Changed::NOTHING,
    );
    let (_, damage) = screen.draw(&gpu, &unpointed(), &target);
    assert_eq!(damage, None, "another picture is new everywhere");
}
