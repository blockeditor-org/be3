use super::*;

#[test]
fn a_frame_needed_before_the_app_lays_out_the_one_in_flight_is_met_by_it() {
    let now = Duration::from_millis(10);
    let asking = |pass| Asking {
        drawing: true,
        seen: true,
        now,
        pass,
        held: false,
        holds_input: false,
    };
    let mut pacing = Pacing::default();
    pacing.need();
    assert_eq!(pacing.ask(asking(1)), Ask::Draw);
    pacing.app_needs();
    pacing.laid_out();
    pacing.presented(now, false, None, false);
    assert_eq!(
        pacing.ask(asking(2)),
        Ask::Nothing,
        "the app said so before it began the frame asked for, which met it"
    );

    pacing.need();
    assert_eq!(pacing.ask(asking(3)), Ask::Draw);
    pacing.laid_out();
    pacing.app_needs();
    pacing.presented(now, false, None, false);
    assert_eq!(
        pacing.ask(asking(4)),
        Ask::Draw,
        "one it needs for what came after it laid out is still to be drawn"
    );
}
