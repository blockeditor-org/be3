use super::*;
use be_sdk_beui::beui::{Modifiers, PenPhase, PointerButton, TouchPhase, Vec2};

/// A drag selects around things even from on one that is selected, where the cursor would move it,
/// or on its handle; a press alone selects what is under it.
#[test]
fn box_and_lasso_select_drag_around_things_by_every_pointer() {
    for tool in ["Box", "Lasso"] {
        for pointer in ["finger", "mouse", "pen"] {
            let shapes = [
                slab(1, CanvasPoint::new(0.0, -100.0)),
                slab(2, CanvasPoint::new(0.0, 60.0)),
            ];
            let mut editor = vector_phone(&shapes);
            let case = format!("{tool} by {pointer}");
            let shows = |editor: &BeuiTest<CanvasRoot>, id: u128| {
                editor.rect_of(&format!("infinite-canvas.entity.{}", Uuid::from_u128(id)))
            };
            let through = |editor: &mut BeuiTest<CanvasRoot>, points: &[Pos2]| {
                let (first, last) = (points[0], points[points.len() - 1]);
                match pointer {
                    "finger" => {
                        editor.fingers(TouchPhase::Start, &[(1, first)]);
                        for at in &points[1..] {
                            editor.fingers(TouchPhase::Move, &[(1, *at)]);
                        }
                        editor.fingers(TouchPhase::End, &[(1, last)]);
                    }
                    "pen" => {
                        editor.pen(PenPhase::Down(PointerButton::Primary), first, 0.5);
                        for at in &points[1..] {
                            editor.pen(PenPhase::Move, *at, 0.5);
                        }
                        editor.pen(PenPhase::Up(PointerButton::Primary), last, 0.0);
                    }
                    _ => editor.drag_along(points),
                }
                editor.settle();
            };
            editor.tap(format!("infinite-canvas.dock.tool.{tool}"));
            let (one, two) = (shows(&editor, 1), shows(&editor, 2));
            through(&mut editor, &[one.center()]);
            assert!(
                editor.shown("infinite-canvas.selection-bar.lock"),
                "{case}: a press selects"
            );
            if (tool, pointer) == ("Box", "finger") {
                editor.snapshot("box_select_shows_no_handles");
            }

            // From the corner of the first, where its handle would be, around the second.
            let out = Vec2::new(24.0, 24.0);
            let around = two.expand(24.0);
            let mut points = vec![one.left_bottom(), around.left_top(), around.left_bottom()];
            points.push(two.right_bottom() + out);
            if tool == "Lasso" {
                points.push(around.right_top());
            }
            through(&mut editor, &points);
            assert_eq!(entities(&editor), shapes, "{case}: nothing moved or grew");
            assert_eq!(shows(&editor, 1), one, "{case}: nor the canvas");

            // Shift adds the first to it.
            editor.hold_modifiers(Modifiers::SHIFT);
            through(&mut editor, &[one.center()]);
            editor.hold_modifiers(Modifiers::NONE);
            editor.tap("infinite-canvas.selection-bar.delete");
            assert_eq!(entities(&editor), [], "{case}: both were selected");
        }
    }
}
