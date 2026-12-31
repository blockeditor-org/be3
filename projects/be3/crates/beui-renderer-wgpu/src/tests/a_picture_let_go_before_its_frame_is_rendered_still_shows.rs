use super::*;

/// The frame prepared holds the texture until the next one is.
#[test]
fn a_picture_let_go_before_its_frame_is_rendered_still_shows() {
    let mut target = Target::new();
    let red = [255, 0, 0, 255];
    let picture = shown(texture_of(&target, 2, &[red; 4]));
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let rect = Rect::from_min_size(pos2(8.0, 8.0), vec2(16.0, 16.0));
    let screen = vec2(SIZE as f32, SIZE as f32);
    let output = context.run(|context| context.painter().texture(rect, &picture, 0.0));
    let everything = Repaint::Everything;
    (target.renderer).prepare(&target.queue, output.main(), screen, 1.0, everything);
    drop((output, picture, context));
    let mut encoder =
        (target.device).create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    target.renderer.render(
        &target.device,
        &target.queue,
        &mut encoder,
        &target.view,
        (SIZE, SIZE),
        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
    );
    target.queue.submit(Some(encoder.finish()));
    assert_eq!(target.read().pixel(16, 16), red);

    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let empty = context.run(|_| {});
    (target.renderer).prepare(
        &target.queue,
        empty.main(),
        screen,
        1.0,
        Repaint::Everything,
    );
    assert_eq!(
        target.renderer.resources().pictures(),
        0,
        "and then it goes"
    );
}
