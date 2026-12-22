use super::*;
use be_lib_window_system::platform::Changed;
use beui_core::frame_output::Moved;

/// A picture handed over (`Target::take_drawn`) says where each frame changed it: everywhere at
/// first, and as a scroll is copied, where the copy landed beside the strip it exposed.
#[test]
fn a_scroll_changes_a_picture_where_it_landed_too() {
    let mut gpu = offscreen_gpu();
    let mut target = present::Target::offscreen(&gpu, SIZE, SIZE);
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let rows = |offset: f32| {
        let output = context.run(|context| {
            for row in 0..20 {
                let shade = (row * 12) as u8;
                context.painter().rect_filled(
                    Rect::from_min_size(pos2(0.0, row as f32 * 4.0 + offset), vec2(64.0, 4.0)),
                    0.0,
                    Color32::from_rgb(shade, 255 - shade, 60),
                );
            }
        });
        output.main().clone()
    };
    assert!(target.take_drawn().is_none(), "nothing is drawn yet");
    target.prepare(&mut gpu, &rows(0.0), 1.0, Color32::BLACK);
    target.present(&mut gpu, Color32::BLACK);
    assert!(matches!(
        target.take_drawn(),
        Some((_, Changed::Everything))
    ));

    let mut scrolled = rows(-6.0);
    let size = SIZE as f32;
    scrolled.changed = true;
    scrolled.moved = Some(Moved {
        from: Rect::from_min_max(pos2(0.0, 6.0), pos2(size, size)),
        by: vec2(0.0, -6.0),
    });
    scrolled.damage = Rect::from_min_max(pos2(0.0, size - 6.0), pos2(size, size)).into();
    target.prepare(&mut gpu, &scrolled, 1.0, Color32::BLACK);
    target.present(&mut gpu, Color32::BLACK);
    let Some((_, Changed::Parts(parts))) = target.take_drawn() else {
        panic!("a scroll changes only parts of the picture");
    };
    assert!(
        parts.contains(&[0, 0, SIZE, SIZE - 6]),
        "where the copy landed: {parts:?}"
    );
    assert!(
        parts.iter().any(|[_, y, _, height]| y + height == SIZE),
        "and the strip it exposed: {parts:?}"
    );
    assert!(target.take_drawn().is_none(), "it is taken once");
}
