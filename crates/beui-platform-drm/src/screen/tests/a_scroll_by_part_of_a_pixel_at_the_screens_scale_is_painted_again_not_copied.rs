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

fn screen(gpu: &Gpu, scale: f32) -> Screen {
    let mut screen = Screen::new(gpu, (WIDTH, HEIGHT), Rotation::Normal);
    screen.scale = scale;
    screen.rect = Rect::from_min_size(pos2(0.0, 0.0), screen.size());
    screen
}

/// A mirrored screen draws the window at a scale of its own, where a scroll by whole points
/// need not move by whole pixels: copying it would land a rounded pixel off, and the error would
/// build with every scroll, so the screen paints what moved again and shows what painting the
/// scrolled window whole shows.
#[test]
fn a_scroll_by_part_of_a_pixel_at_the_screens_scale_is_painted_again_not_copied() {
    let (device, queue) = vulkan_device();
    let gpu = Gpu::new(device, queue, FORMAT, &Default::default());
    let context = beui_host::native::context();
    let frame = Frame {
        clear: Color32::BLACK,
        pointer: pos2(0.0, 0.0),
        sprite: Pointer::Hidden,
    };
    let target = target(&gpu);
    let scale = 4.0 / 3.0;
    let mut mirrored = screen(&gpu, scale);
    let size = mirrored.size();
    mirrored.prepare(&gpu, &rows(&context, 0.0));
    let (commands, _) = mirrored.draw(&gpu, &frame, &target);
    gpu.queue().submit([commands]);

    // 5 points are 6⅔ pixels here.
    let mut scrolled = rows(&context, -5.0);
    scrolled.changed = true;
    scrolled.moved = Some(Moved {
        from: Rect::from_min_max(pos2(0.0, 5.0), pos2(size.x, size.y)),
        by: vec2(0.0, -5.0),
    });
    scrolled.damage = Rect::from_min_max(pos2(0.0, size.y - 5.0), pos2(size.x, size.y)).into();
    mirrored.change(&scrolled, Color32::BLACK);
    assert!(
        mirrored.moved.is_none(),
        "a move by part of a pixel is not copied"
    );
    mirrored.prepare(&gpu, &scrolled);
    let (commands, _) = mirrored.draw(&gpu, &frame, &target);
    gpu.queue().submit([commands]);
    let painted = mirrored.capture(&gpu).expect("the screen reads back");

    let mut whole = screen(&gpu, scale);
    whole.prepare(&gpu, &rows(&context, -5.0));
    let (commands, _) = whole.draw(&gpu, &frame, &target);
    gpu.queue().submit([commands]);
    let whole = whole.capture(&gpu).expect("the screen reads back");
    assert!(
        painted.rgba == whole.rgba,
        "the scrolled rows are what painting it all draws"
    );
}
