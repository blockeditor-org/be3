use super::*;
use be_lib_geometry::Pos2;

#[test]
fn a_recorder_sees_input_in_logical_pixels_and_only_later_resizes() {
    let record = Record::default();
    let mut recorder = Recorder::new(record.clone());
    recorder.windows()[0].reports.scaled(2.0);
    recorder.windows()[0].reports.resized(400, 300);
    assert!(recorder.has_events());
    recorder.take_reports();
    recorder.event(Event::Input {
        window: WindowId::MAIN,
        input: Input::PointerMoved(Pos2::new(81.0, 59.0)),
        at: Instant::now(),
        scale: 2.0,
    });
    recorder.event(Event::Input {
        window: WindowId::MAIN,
        input: Input::Focus(true),
        at: Instant::now(),
        scale: 2.0,
    });
    recorder.event(Event::Input {
        window: WindowId::MAIN,
        input: Input::Scroll(ScrollDelta::Pixels(Vec2::new(0.0, -40.0))),
        at: Instant::now(),
        scale: 2.0,
    });
    recorder.windows()[0].reports.resized(480, 360);
    recorder.take_reports();
    assert_eq!(
        record.state().seen,
        [
            Seen::Moved(41, 30),
            Seen::Scrolled(Direction::Down),
            Seen::Resized(240, 180),
        ]
    );
    assert!(recorder.close_requested());
    assert!(record.exited());
}
