use super::*;
use be_sdk_beui::beui::{Key, Modifiers, Rect, pos2};
use beui_reactive::computations_run;

/// `near` shapes in view, and `away` more far from it, of several kinds.
fn board(near: usize, away: usize) -> Vec<CanvasEntity> {
    (0..near + away)
        .map(|index| {
            let at = match index < near {
                true => CanvasPoint::new(index as f32 * 80.0 - 160.0, 0.0),
                false => CanvasPoint::new(
                    20_000.0 + (index % 40) as f32 * 80.0,
                    (index / 40) as f32 * 60.0,
                ),
            };
            let mut shape = placed(index as u128 + 1, CanvasShape::Rectangle, at);
            shape.transform.size = CanvasPoint::new(60.0, 40.0);
            match index % 5 {
                1 => shape.shape = CanvasShape::Ellipse,
                2 => {
                    shape.shape = CanvasShape::Text;
                    shape.text = "Text".into();
                }
                3 => {
                    shape.shape = CanvasShape::Frame;
                    shape.transform.size = CanvasPoint::new(70.0, 50.0);
                }
                4 => {
                    shape.shape = CanvasShape::Editor;
                    shape.block = Some(Uuid::from_u128(1 << 64 | index as u128));
                }
                _ => {}
            }
            shape
        })
        .collect()
}

/// The nodes a canvas holds after each step, and the effects and memos that ran in it.
fn work(near: usize, away: usize) -> Vec<(&'static str, usize, u64)> {
    let before = computations_run();
    let mut editor = editor(&board(near, away));
    let mut steps = Vec::new();
    let mut before = before;
    let mut note = |step, editor: &BeuiTest<CanvasRoot>| {
        let now = computations_run();
        let nodes = editor.document().performance().latest().nodes;
        steps.push((step, nodes, now - before));
        before = now;
    };
    note("open", &editor);
    let view = Rect::from_min_size(pos2(0.0, 0.0), editor.rect().size());
    editor.set_view(view.translate(Vec2::new(30.0, 0.0)), 1.0);
    editor.run();
    note("pan", &editor);
    editor.key(
        Key::A,
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    editor.run();
    note("select all", &editor);
    steps
}

#[test]
fn opening_and_selecting_build_nothing_for_what_is_out_of_view() {
    let few = work(5, 100);
    assert_eq!(few, work(5, 1_000));
    for (few, more) in few.iter().zip(work(10, 95)) {
        assert!(more.1 > few.1, "{}: {more:?} for ten in view", few.0);
    }
}
