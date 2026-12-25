use super::*;
use be_sdk_beui::beui::{PenPhase, PointerButton, Rect, pos2};

/// More shapes of one size in view than are built.
#[test]
fn what_is_being_drawn_is_built_at_once_on_a_crowded_board() {
    let shapes: Vec<CanvasEntity> = (0..2_800)
        .map(|index| {
            let at = CanvasPoint::new(
                (index % 70) as f32 * 130.0 - 4_550.0,
                (index / 70) as f32 * 130.0 - 2_600.0,
            );
            placed(index + 1, CanvasShape::Rectangle, at)
        })
        .collect();
    let id = |entity: &CanvasEntity| format!("infinite-canvas.entity.{}", entity.id);
    let whole = |editor: &mut BeuiTest<CanvasRoot>| {
        let size = editor.rect().size();
        let center = pos2(size.x / 2.0, size.y / 2.0);
        editor.set_view(Rect::from_center_size(center, size * 0.1), 0.1);
        editor.run();
        editor.settle();
    };
    let mut drawer = editor(&shapes);
    let mut watcher = editor(&shapes);
    for editor in [&mut drawer, &mut watcher] {
        whole(editor);
        assert!(!editor.shown(&id(&shapes[0])), "too many to build");
    }

    drawer.click("infinite-canvas.dock.tool.Pen");
    let at = drawer.rect_of("infinite-canvas.canvas").center();
    drawer.pen(PenPhase::Down(PointerButton::Primary), at, 0.5);
    drawer.pen(PenPhase::Move, at + Vec2::new(3.0, 2.0), 0.5);
    let stroke = entities(&drawer).pop().expect("the stroke is written");
    assert_eq!(stroke.shape, CanvasShape::Freehand);
    assert!(drawer.shown(&id(&stroke)), "a stroke is ink from its start");
    for operation in drawer.store().take_written(None) {
        watcher.store().apply_elsewhere(None, operation);
    }
    watcher.step(Vec::new());
    assert!(watcher.shown(&id(&stroke)), "and so it is for a peer");
    drawer.pen(PenPhase::Up(PointerButton::Primary), at, 0.0);
    drawer.settle();
    assert!(drawer.shown(&id(&stroke)), "and once it is drawn");
}
