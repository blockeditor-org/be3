use super::*;
use beui_core::frame_output::Moved;

/// Rows 4 points tall, shaded apart, `offset` points down the screen.
fn rows(context: &beui::native::Context, offset: f32) -> beui::native::WindowOutput {
    context
        .run(|context| {
            let painter = context.painter();
            for row in 0..10 {
                let shade = (row * 25) as u8;
                painter.rect_filled(
                    Rect::from_min_size(pos2(0.0, row as f32 * 4.0 + offset), vec2(32.0, 4.0)),
                    0.0,
                    Color32::from_rgb(shade, 255 - shade, 60),
                );
            }
        })
        .main()
        .clone()
}

/// A window whose rows scrolled is drawn by copying what the screen showed by the scroll and
/// painting only the strip it exposed: the display is told where the copy landed, and the
/// screen shows what painting the scrolled window whole shows.
#[test]
fn a_scrolled_window_is_copied_on_the_screen_and_shows_what_a_full_repaint_would() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device, queue, FORMAT, &Default::default());
    let context = beui_host::native::context();
    let frame = Frame {
        clear: Color32::BLACK,
        pointer: pos2(0.0, 0.0),
        sprite: Pointer::Hidden,
    };
    let target = target(&gpu);
    let size = vec2(WIDTH as f32, HEIGHT as f32);
    let mut screen = Screen::new(&gpu, (WIDTH, HEIGHT), Rotation::Normal);
    screen.rect = Rect::from_min_size(pos2(0.0, 0.0), size);
    let first = rows(&context, 0.0);
    screen.prepare(&gpu, &first);
    let (commands, _) = screen.draw(&gpu, &frame, &target);
    gpu.queue().submit([commands]);

    let mut scrolled = rows(&context, -6.0);
    scrolled.changed = true;
    scrolled.moved = Some(Moved {
        from: Rect::from_min_max(pos2(0.0, 6.0), pos2(size.x, size.y)),
        by: vec2(0.0, -6.0),
    });
    scrolled.damage = Rect::from_min_max(pos2(0.0, size.y - 6.0), pos2(size.x, size.y)).into();
    screen.change(&scrolled, Color32::BLACK);
    screen.prepare(&gpu, &scrolled);
    let (commands, damage) = screen.draw(&gpu, &frame, &target);
    gpu.queue().submit([commands]);
    let damage = damage.expect("a scroll changes only part of the screen");
    let landed =
        Rectangle::<i32, Physical>::new((0, 0).into(), (WIDTH as i32, HEIGHT as i32 - 6).into());
    assert!(
        damage.iter().any(|rect| rect.contains_rect(landed)),
        "the display is told where the copy landed: {damage:?}"
    );
    let copied = screen.capture(&gpu).expect("the screen reads back");

    let mut whole = Screen::new(&gpu, (WIDTH, HEIGHT), Rotation::Normal);
    whole.rect = Rect::from_min_size(pos2(0.0, 0.0), size);
    whole.prepare(&gpu, &rows(&context, -6.0));
    let (commands, _) = whole.draw(&gpu, &frame, &target);
    gpu.queue().submit([commands]);
    let whole = whole.capture(&gpu).expect("the screen reads back");
    assert!(
        copied.rgba == whole.rgba,
        "the copied rows and the repainted strip are what painting it all draws"
    );

    // Without the copy, painting only the strip leaves the rows where they were.
    let mut unmoved = Screen::new(&gpu, (WIDTH, HEIGHT), Rotation::Normal);
    unmoved.rect = Rect::from_min_size(pos2(0.0, 0.0), size);
    unmoved.prepare(&gpu, &first);
    let (commands, _) = unmoved.draw(&gpu, &frame, &target);
    gpu.queue().submit([commands]);
    unmoved.damage(Repaint::Region {
        region: scrolled.damage,
        background: Color32::BLACK,
    });
    unmoved.prepare(&gpu, &scrolled);
    let (commands, _) = unmoved.draw(&gpu, &frame, &target);
    gpu.queue().submit([commands]);
    let unmoved = unmoved.capture(&gpu).expect("the screen reads back");
    assert!(
        unmoved.rgba != whole.rgba,
        "the test tells a copy from no copy"
    );
}
