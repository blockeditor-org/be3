use super::*;

#[test]
fn a_turned_screen_draws_its_picture_turned_onto_the_panel() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device.clone(), queue.clone(), FORMAT);
    let mut screen = Screen::new((WIDTH, HEIGHT), Rotation::Clockwise90);
    assert_eq!(
        screen.picture(),
        (HEIGHT, WIDTH),
        "the picture stands upright"
    );
    let shown = picture(&gpu, screen.picture(), RED);
    fill(&gpu, &shown, [0, 0, 4, 4], BLUE);
    screen.show(&gpu, &shown, &Changed::Everything);
    let target = target(&gpu);
    let (commands, damage) = screen.draw(&gpu, &unpointed(), &target);
    gpu.queue().submit([commands]);
    assert_eq!(damage, None);
    let pixels = read(&device, &queue, &target);
    assert_eq!(
        pixel(&pixels, WIDTH - 2, 1),
        BLUE,
        "the picture's top left corner is at the panel's top right"
    );
    assert_eq!(pixel(&pixels, 1, 1), RED);
    assert_eq!(pixel(&pixels, WIDTH - 2, HEIGHT - 2), RED);

    fill(&gpu, &shown, [16, 10, 4, 4], BLUE);
    screen.show(&gpu, &shown, &Changed::Parts(vec![[16, 10, 4, 4]]));
    let (commands, damage) = screen.draw(&gpu, &unpointed(), &target);
    gpu.queue().submit([commands]);
    let square = Rectangle::<i32, Physical>::new((18, 16).into(), (4, 4).into());
    assert_eq!(
        damage,
        Some(vec![square]),
        "the damage is where the square lands on the panel"
    );
    let pixels = read(&device, &queue, &target);
    assert_eq!(pixel(&pixels, 19, 17), BLUE);
}
