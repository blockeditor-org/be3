use super::*;

#[test]
fn a_pen_draws_where_the_settings_have_it_until_a_tool_is_chosen() {
    for profile in [CanvasProfile::Prototyping, CanvasProfile::Raster] {
        let mut editor = drawn_with_a_pen(profile);
        assert!(
            editor.window().every_sample,
            "a first stroke loses none of its samples"
        );
        finger_and_mouse(&mut editor);
        assert!(
            entities(&editor).is_empty(),
            "{profile:?}: a finger and a mouse draw nothing"
        );
        stroke(&mut editor);
        let drawn = match profile {
            CanvasProfile::Raster => CanvasShape::Raster,
            _ => CanvasShape::Freehand,
        };
        let shapes = |editor: &BeuiTest<CanvasRoot>| {
            entities(editor)
                .iter()
                .map(|entity| entity.shape)
                .collect::<Vec<_>>()
        };
        assert_eq!(shapes(&editor), [drawn]);
        assert!(selects(&editor), "the pen drew with no tool chosen");

        editor.click("infinite-canvas.dock.tool.Select");
        assert!(!editor.window().every_sample);
        let before = entities(&editor);
        let from = editor.rect_of("infinite-canvas.canvas").center() - Vec2::new(200.0, 100.0);
        editor.pen(PenPhase::Down(PointerButton::Primary), from, 0.5);
        editor.pen(PenPhase::Move, from + MOVE, 0.7);
        editor.pen(PenPhase::Up(PointerButton::Primary), from + MOVE, 0.0);
        assert_eq!(
            entities(&editor),
            before,
            "{profile:?}: a pen selects with the select tool chosen"
        );
    }
}
