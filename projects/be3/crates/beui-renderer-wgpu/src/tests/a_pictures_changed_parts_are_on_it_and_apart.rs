use super::*;
use be_lib_window_system::platform::Changed;
use beui_types::geometry::Region;

#[test]
fn a_pictures_changed_parts_are_on_it_and_apart() {
    let mut gpu = offscreen_gpu();
    let mut target = present::Target::offscreen(&gpu, SIZE, SIZE);
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut drawn = |damage: Region| {
        let mut output = context.run(|_| {}).main().clone();
        output.changed = true;
        output.damage = damage;
        target.prepare(&mut gpu, &output, 1.0, Color32::BLACK);
        target.present(&mut gpu, Color32::BLACK);
        let (_, changed) = target.take_drawn()?;
        Some(changed)
    };
    let rect = |left, top, width, height| Rect::from_min_size(pos2(left, top), vec2(width, height));
    assert!(matches!(drawn(Region::NOTHING), Some(Changed::Everything)));

    let size = SIZE as f32;
    let off = rect(size + 4.0, 4.0, 8.0, 8.0);
    assert!(drawn(off.into()).is_none(), "a change off the window");

    // A cross, whose arms a region keeps apart as their bounds are mostly neither.
    let cross = Region::from(rect(0.0, 28.0, 60.0, 2.0)).union(rect(28.0, 0.0, 2.0, 60.0).into());
    assert_eq!(cross.rects().len(), 2);
    let Some(Changed::Parts(parts)) = drawn(cross) else {
        panic!("a cross changes only a part");
    };
    assert_eq!(parts, [[0, 0, 60, 60]]);
}
