use super::*;
use be_sdk_beui::beui::{PenPhase, PointerButton, TouchPhase};
use be_sdk_beui::{Motion, Preferences, ThemeKind};

/// What an E-paper tablet's settings have the host tell each app.
fn on_epaper(mut editor: BeuiTest<CanvasRoot>) -> BeuiTest<CanvasRoot> {
    editor.set_preferences(Preferences {
        theme: ThemeKind::EPaper,
        motion: Motion::Instant,
        ..Preferences::default()
    });
    editor.run();
    editor
}

fn stroke(editor: &mut BeuiTest<CanvasRoot>) {
    let from = editor.rect_of("infinite-canvas.canvas").center();
    let to = from + Vec2::new(90.0, 40.0);
    editor.pen(PenPhase::Down(PointerButton::Primary), from, 0.5);
    editor.pen(PenPhase::Move, to, 0.7);
    editor.pen(PenPhase::Up(PointerButton::Primary), to, 0.0);
    editor.run();
}

#[test]
fn on_e_paper_a_pen_draws_from_the_start_and_a_finger_selects() {
    let mut editor = on_epaper(editor(&[]));
    editor.snapshot("an_empty_canvas_on_e_paper");
    let from = editor.rect_of("infinite-canvas.canvas").center();
    editor.fingers(TouchPhase::Start, &[(1, from)]);
    editor.fingers(TouchPhase::Move, &[(1, from + Vec2::new(60.0, 30.0))]);
    editor.fingers(TouchPhase::End, &[(1, from + Vec2::new(60.0, 30.0))]);
    assert!(entities(&editor).is_empty(), "a finger draws nothing");

    stroke(&mut editor);
    let [ink] = &entities(&editor)[..] else {
        panic!("one stroke is one entity");
    };
    assert_eq!(ink.shape, CanvasShape::Freehand);

    let mut raster = Canvas::default();
    raster.profile = CanvasProfile::Raster;
    let mut editor = on_epaper(open(&raster, false, &[]));
    stroke(&mut editor);
    assert!(
        pressed(&editor, "infinite-canvas.dock.tool.pencil"),
        "with pixels, the pen is the pencil"
    );
    assert_eq!(entities(&editor).len(), 1);
}
