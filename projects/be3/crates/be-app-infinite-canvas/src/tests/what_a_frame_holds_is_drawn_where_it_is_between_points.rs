use super::*;
use be_sdk_beui::beui::Rect;

/// Layout rounds a node's place to whole points, which a zoom would make a jump one sees.
#[test]
fn what_a_frame_holds_is_drawn_where_it_is_between_points() {
    let ids = [1u128, 2, 3, 4].map(Uuid::from_u128);
    let drawn = |by: Vec2, inner_by: Vec2, scale: f32| {
        let mut frame = frame(9, CanvasPoint::default(), CanvasPoint::new(240.0, 220.0));
        let mut inner = self::frame(10, CanvasPoint::default(), CanvasPoint::new(120.0, 90.0));
        inner.name_holder(frame.id);
        let held = ids.map(|id| {
            let at = id.as_u128() as f32;
            let mut held = slab(id.as_u128(), CanvasPoint::default());
            held.set_size(CanvasPoint::new(31.0, 22.5));
            held.center_at(CanvasPoint::new(at * 23.3 - 60.0, at * 11.7 - 20.0));
            if at % 2.0 == 0.0 {
                held.shape = CanvasShape::Text;
                held.text = "Held".into();
            }
            held.name_holder(if at < 3.0 { frame.id } else { inner.id });
            held
        });
        frame.center_at(CanvasPoint::new(by.x, by.y));
        inner.center_at(CanvasPoint::new(inner_by.x, inner_by.y));
        let mut editor = vector_editor(&[vec![frame, inner], held.to_vec()].concat());
        let shown = editor.rect_of("infinite-canvas.canvas").center();
        let size = editor.rect().size() * scale;
        editor.set_view(Rect::from_center_size(shown, size), scale);
        editor.run();
        editor.settle();
        ids.map(|id| editor.rect_of(&format!("infinite-canvas.entity.{id}")))
    };
    let (by, inner_by) = (Vec2::new(-7.3, 3.7), Vec2::new(20.4, 30.3));
    for scale in [1.0, 6.5, 0.4] {
        let was = drawn(Vec2::ZERO, Vec2::ZERO, scale);
        let now = drawn(by, inner_by, scale);
        for (index, (was, now)) in was.into_iter().zip(now).enumerate() {
            let by = if index < 2 { by } else { by + inner_by };
            let off = now.min - was.min - by * scale;
            assert!(
                off.length() < 0.02,
                "thing {index} is {off:?} off at {scale}"
            );
        }
    }
}
