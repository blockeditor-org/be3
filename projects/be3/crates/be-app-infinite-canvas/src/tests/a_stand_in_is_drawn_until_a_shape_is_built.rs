use super::*;
use be_sdk_beui::beui::{Rect, pos2};
use be_type_infinite_canvas::{CanvasHue, CanvasTone};

/// One shape of each kind first, and more than a frame builds after them.
#[test]
fn a_stand_in_is_drawn_until_a_shape_is_built() {
    let kinds = [
        CanvasShape::Rectangle,
        CanvasShape::Ellipse,
        CanvasShape::Diamond,
        CanvasShape::Text,
        CanvasShape::Path,
        CanvasShape::Image,
    ];
    let shapes: Vec<CanvasEntity> = (0..480)
        .map(|index: u128| {
            let (column, row) = ((index % 24) as f32, (index / 24) as f32);
            let at = CanvasPoint::new((column - 11.5) * 160.0, (row - 9.5) * 120.0);
            let kind = kinds[index as usize % kinds.len()];
            let mut shape = match kind {
                CanvasShape::Path => {
                    // A corner, or a tap of the pen.
                    let points = [
                        at,
                        CanvasPoint::new(at.x + 50.0, at.y - 60.0),
                        CanvasPoint::new(at.x + 100.0, at.y),
                    ];
                    let tap = index % 24 == 4;
                    let mut path = match tap {
                        true => CanvasEntity::pen(&[CanvasSample::new(points[0], 0.5)], 1.0),
                        false => CanvasEntity::path(&points),
                    };
                    path = path.with_id(Uuid::from_u128(index + 1));
                    if tap {
                        path.style.stroke_width = 24.0;
                    }
                    path
                }
                _ => placed(index + 1, kind, at),
            };
            if kind != CanvasShape::Path {
                shape.set_size(CanvasPoint::new(110.0, 70.0));
                shape.turn_to((index / 24 % 3) as f32 * 0.3);
            }
            if index % 4 < 2 {
                shape.style.fill = CanvasFill::Solid;
                shape.style.fill_color = CanvasColor::Palette {
                    hue: CanvasHue::Blue,
                    tone: CanvasTone::Soft,
                };
            }
            if kind == CanvasShape::Text {
                shape.text = "Some text".into();
            }
            shape
        })
        .collect();
    let mut editor = editor(&shapes);
    let size = editor.rect().size();
    let center = pos2(size.x / 2.0, size.y / 2.0);
    editor.set_view(Rect::from_min_size(pos2(0.0, 90_000.0), size), 1.0);
    editor.run();
    editor.settle();
    editor.set_view(Rect::from_center_size(center, size * 0.3), 0.3);
    editor.step(Vec::new());
    editor.snapshot("a_stand_in_is_drawn_until_a_shape_is_built.before");
    editor.settle();
    editor.snapshot("a_stand_in_is_drawn_until_a_shape_is_built.after");
}
