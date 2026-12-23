use be_lib_ui_types::input::Pen;

use super::*;

#[test]
fn a_finger_or_pen_handed_to_the_placer_goes_on_there_from_where_it_went_down() {
    let test = canvas_with_editor();
    let pen = |phase, x: f32, y: f32| Input::Pen {
        phase,
        pos: pos2(x, y),
        pen: Pen::default(),
    };
    let down = PenPhase::Down(PointerButton::Primary);
    let up = PenPhase::Up(PointerButton::Primary);
    type Step<'a> = &'a dyn Fn(usize, f32) -> Input;
    let touched: Step = &|step, x| {
        let phase = [TouchPhase::Start, TouchPhase::Move, TouchPhase::End][step];
        touch(1, phase, x, 250.0)
    };
    let penned: Step = &|step, x| pen([down, PenPhase::Move, up][step], x, 250.0);
    for (step, dy) in [(touched, 100.0), (penned, 100.0)] {
        let in_canvas = |mut input: Input| {
            match &mut input {
                Input::Touch { pos, .. } | Input::Pen { pos, .. } => pos.y -= dy,
                _ => {}
            }
            input
        };
        let mut router = Router::new(ROOT);
        router.route(&test, step(0, 250.0));
        router.route(&test, step(1, 260.0));
        let handed = router.hand_over(&test, EDITOR, CANVAS);
        let heard = inputs_for(&handed, EDITOR);
        assert_eq!(heard.last(), Some(&Input::PointersCancelled));
        assert_eq!(router.focused(), Some(EDITOR), "the press was its own");
        assert_eq!(
            inputs_for(&handed, CANVAS),
            [in_canvas(step(0, 150.0)), in_canvas(step(1, 160.0))]
        );
        let released = router.route(&test, step(2, 270.0));
        assert_eq!(inputs_for(&released, CANVAS), [in_canvas(step(2, 170.0))]);
        assert!(
            router.hand_over(&test, EDITOR, CANVAS).is_empty(),
            "none is held"
        );
    }
}
