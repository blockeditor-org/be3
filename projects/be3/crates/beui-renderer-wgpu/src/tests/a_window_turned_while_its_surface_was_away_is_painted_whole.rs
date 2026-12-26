use super::*;
use be_lib_window_system::platform::Changed;

#[test]
fn a_window_turned_while_its_surface_was_away_is_painted_whole() {
    let mut gpu = offscreen_gpu();
    let mut target = present::Target::offscreen(&gpu, SIZE, SIZE * 2);
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut output = context.run(|_| {}).main().clone();
    output.changed = true;
    target.prepare(&mut gpu, &output, 1.0, Color32::BLACK);
    target.present(&mut gpu, Color32::BLACK);
    let _ = target.take_drawn();

    target.detach();
    output.changed = false;
    target.resize(&gpu, SIZE * 2, SIZE);
    assert!(target.prepare(&mut gpu, &output, 1.0, Color32::BLACK));
    target.present(&mut gpu, Color32::BLACK);
    let (picture, changed) = target.take_drawn().expect("the turned window was painted");
    assert_eq!((picture.width(), picture.height()), (SIZE * 2, SIZE));
    assert!(matches!(changed, Changed::Everything));
}
