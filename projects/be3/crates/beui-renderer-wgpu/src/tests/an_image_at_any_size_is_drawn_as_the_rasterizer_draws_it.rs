use super::*;

/// The rasterizer (vello_cpu) knows no smaller levels of an image, so a fault every drawing on the
/// gpu shares shows beside it.
#[test]
fn an_image_at_any_size_is_drawn_as_the_rasterizer_draws_it() {
    const SIDE: u32 = 60;
    let quarters: Vec<u8> = (0..SIDE * SIDE)
        .flat_map(|at| match (at % SIDE < SIDE / 2, at / SIDE < SIDE / 2) {
            (true, true) => [220, 30, 30, 255],
            (false, true) => [30, 200, 40, 255],
            (true, false) => [40, 60, 230, 255],
            (false, false) => [240, 220, 20, 255],
        })
        .collect();
    let image = Image::from_rgba(SIDE, SIDE, quarters);
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    for tint in [Color32::WHITE, Color32::from_rgb(120, 255, 200)] {
        for scale in [1.0, 0.63, 0.44, 0.2, 0.1] {
            let side = SIDE as f32 * scale;
            let output = target.draw_in(
                &context,
                Color32::BLACK,
                |_| Repaint::Everything,
                |painter| {
                    painter.image(
                        Rect::from_min_size(Pos2::ZERO, Vec2::splat(side)),
                        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                        &image,
                        tint,
                        0.0,
                        true,
                    );
                },
            );
            let painting = beui_core::painting::painting(
                output.main(),
                vec2(SIZE as f32, SIZE as f32),
                1.0,
                Color32::BLACK,
                beui_core::painting::Punches::Shown,
            )
            .expect("the frame paints");
            let expected = beui_paint_raster::rasterize(&painting.frame, [0, 0, 0, 255], |key| {
                painting.textures.get(&key)
            })
            .expect("the painting rasterizes");
            let drawn = target.read();
            for (at, want) in expected.rgba.iter().enumerate() {
                let (x, y) = (at as u32 % SIZE, at as u32 / SIZE);
                // Where quarters meet, a smaller level blends more of the image into a pixel.
                let seam = |at: u32| (at as f32 + 0.5 - side / 2.0).abs() <= 2.0;
                if seam(x) || seam(y) {
                    continue;
                }
                let got = drawn.pixel(x, y);
                let off = want.iter().zip(got).map(|(want, got)| want.abs_diff(got));
                assert!(
                    off.max() <= Some(4),
                    "at {scale} of its size, tinted {tint:?}, ({x}, {y}) is {got:?} where the rasterizer draws {want:?}"
                );
            }
        }
    }
}
