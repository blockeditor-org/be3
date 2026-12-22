use super::*;

#[test]
fn settling_tells_the_display_everything_drawn_while_hurried() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device, queue, FORMAT);
    let mut screen = Screen::new((WIDTH, HEIGHT), Rotation::Normal);
    let shown = picture(&gpu, (WIDTH, HEIGHT), RED);
    screen.show(&gpu, &shown, &Changed::Everything);
    let target = target(&gpu);
    let draw = |screen: &mut Screen, changed: &[[u32; 4]]| {
        screen.show(&gpu, &shown, &Changed::Parts(changed.to_vec()));
        let (commands, damage) = screen.draw(&gpu, &unpointed(), &target);
        gpu.queue().submit([commands]);
        damage
    };

    draw(&mut screen, &[]);
    draw(&mut screen, &[]);
    screen.hurry();
    draw(&mut screen, &[[2, 2, 4, 4]]);
    draw(&mut screen, &[[20, 10, 4, 4]]);
    screen.settle();
    assert!(screen.dirty(), "a settling screen asks for a frame");

    let both = Rectangle::<i32, Physical>::new((2, 2).into(), (22, 12).into());
    assert_eq!(
        draw(&mut screen, &[]),
        Some(vec![both]),
        "settling names what was drawn while hurried, not all of the screen"
    );
    assert_eq!(
        draw(&mut screen, &[]),
        Some(Vec::new()),
        "the next frame is back to naming only what changed"
    );
}
