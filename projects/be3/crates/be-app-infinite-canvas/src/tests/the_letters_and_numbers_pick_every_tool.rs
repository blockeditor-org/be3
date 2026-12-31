use super::*;
use be_sdk_beui::beui::{Key, Modifiers, Vec2};

#[test]
fn the_letters_and_numbers_pick_every_tool() {
    let mut editor = editor(&[]);
    let canvas = editor.rect_of("infinite-canvas.canvas");
    let origin = canvas.min + Vec2::new(40.0, 100.0);
    let tools = [
        (Key::R, CanvasShape::Rectangle),
        (Key::Two, CanvasShape::Rectangle),
        (Key::D, CanvasShape::Diamond),
        (Key::Three, CanvasShape::Diamond),
        (Key::O, CanvasShape::Ellipse),
        (Key::Four, CanvasShape::Ellipse),
        (Key::A, CanvasShape::Path),
        (Key::Five, CanvasShape::Path),
        (Key::L, CanvasShape::Path),
        (Key::Six, CanvasShape::Path),
        (Key::P, CanvasShape::Freehand),
        (Key::Seven, CanvasShape::Freehand),
        (Key::T, CanvasShape::Text),
        (Key::Eight, CanvasShape::Text),
        (Key::F, CanvasShape::Frame),
    ];
    for (index, (key, shape)) in tools.into_iter().enumerate() {
        let from = origin + Vec2::new((index % 5) as f32 * 120.0, (index / 5) as f32 * 120.0);
        editor.key(Key::Escape, Modifiers::NONE);
        let before: HashSet<Uuid> = entities(&editor).iter().map(|entity| entity.id).collect();
        editor.key(key, Modifiers::NONE);
        editor.drag_along(&[
            from,
            from + Vec2::new(30.0, 20.0),
            from + Vec2::new(60.0, 40.0),
        ]);
        if shape == CanvasShape::Text {
            // A text box is written with its first keystroke.
            editor.type_text("x");
        }
        let drawn: Vec<CanvasEntity> = entities(&editor)
            .into_iter()
            .filter(|entity| !before.contains(&entity.id))
            .collect();
        assert_eq!(drawn.len(), 1, "{key:?} draws one shape");
        assert_eq!(
            drawn[0].shape, shape,
            "{key:?} picks the tool for {shape:?}"
        );
        assert_eq!(
            drawn[0].style.end_arrowhead == CanvasArrowhead::Arrow,
            matches!(key, Key::A | Key::Five),
            "{key:?} draws an arrow only for the arrow tool"
        );
    }

    let count = entities(&editor).len();
    for (row, key) in [Key::V, Key::One].into_iter().enumerate() {
        editor.key(Key::R, Modifiers::NONE);
        editor.key(key, Modifiers::NONE);
        let from = origin + Vec2::new(620.0, row as f32 * 120.0);
        editor.drag(from, from + Vec2::new(60.0, 40.0));
        assert_eq!(
            entities(&editor).len(),
            count,
            "{key:?} selects, drew {:?}",
            entities(&editor).last()
        );
    }
    editor.key(Key::R, Modifiers::NONE);
    editor.key(
        Key::V,
        Modifiers {
            shift: true,
            ..Modifiers::NONE
        },
    );
    let from = origin + Vec2::new(620.0, 240.0);
    editor.drag(from, from + Vec2::new(60.0, 40.0));
    assert_eq!(
        entities(&editor).len(),
        count,
        "Shift+V lassoes rather than draws"
    );
    for (row, key) in [Key::E, Key::Zero].into_iter().enumerate() {
        editor.key(Key::R, Modifiers::NONE);
        editor.key(key, Modifiers::NONE);
        let erased = origin + Vec2::new(30.0, 20.0 + 120.0 * row as f32);
        editor.drag(erased - Vec2::new(50.0, 0.0), erased);
        let left = entities(&editor).len();
        assert_eq!(left, count - row - 1, "{key:?} picks the eraser");
    }
    editor.key(Key::Plus, Modifiers::CTRL);
    editor.settle();
    assert_ne!(editor.label("editor.zoom"), "100%");
    editor.key(Key::Zero, Modifiers::CTRL);
    editor.settle();
    assert_eq!(
        editor.label("editor.zoom"),
        "100%",
        "Ctrl+0 is the camera's"
    );
}
