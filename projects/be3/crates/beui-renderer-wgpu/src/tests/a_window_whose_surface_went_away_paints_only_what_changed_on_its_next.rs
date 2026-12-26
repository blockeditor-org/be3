use super::*;
use be_lib_window_system::platform::Changed;

/// A phone's window loses its surface each time the app is left.
#[test]
fn a_window_whose_surface_went_away_paints_only_what_changed_on_its_next() {
    let mut gpu = offscreen_gpu();
    let mut target = present::Target::offscreen(&gpu, SIZE, SIZE);
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut output = context.run(|_| {}).main().clone();
    output.changed = true;
    assert!(target.prepare(&mut gpu, &output, 1.0, Color32::BLACK));
    target.present(&mut gpu, Color32::BLACK);
    let _ = target.take_drawn();

    target.detach();
    output.changed = false;
    assert!(
        target.prepare(&mut gpu, &output, 1.0, Color32::BLACK),
        "the next surface shows nothing yet"
    );
    target.present(&mut gpu, Color32::BLACK);
    assert!(target.take_drawn().is_none(), "nothing is painted again");
    assert!(!target.prepare(&mut gpu, &output, 1.0, Color32::BLACK));

    target.detach();
    output.changed = true;
    output.damage = Rect::from_min_size(pos2(4.0, 4.0), vec2(8.0, 8.0)).into();
    target.note(&output, 1.0, Color32::BLACK);
    output.changed = false;
    target.prepare(&mut gpu, &output, 1.0, Color32::BLACK);
    target.present(&mut gpu, Color32::BLACK);
    let Some((_, Changed::Parts(parts))) = target.take_drawn() else {
        panic!("only what changed while it had no surface is painted");
    };
    assert_eq!(parts, [[4, 4, 8, 8]]);
}
