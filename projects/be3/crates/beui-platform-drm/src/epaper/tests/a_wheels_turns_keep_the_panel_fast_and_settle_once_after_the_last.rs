use super::*;

#[test]
fn a_wheels_turns_keep_the_panel_fast_and_settle_once_after_the_last() {
    let at = Duration::from_millis;
    let mut pace = Pace::default();
    pace.input(Input::Scroll, at(0));
    assert_eq!(pace.step(at(0)), Some(Change::Hurry));
    pace.drew(at(10));
    assert_eq!(pace.step(at(180)), None, "the wheel may turn on");
    pace.input(Input::Scroll, at(200));
    pace.drew(at(210));
    assert_eq!(pace.step(at(400)), None);
    assert_eq!(pace.settles_at(), Some(at(200) + TURNING));
    assert_eq!(pace.step(at(200) + TURNING), Some(Change::Settle));
    assert_eq!(pace.step(at(1_000)), None, "it settles once");
}
