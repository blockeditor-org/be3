use super::*;

/// Something was on the screen before, so it says so as soon as any page does.
#[test]
fn a_session_signed_in_to_or_switched_to_has_the_ordinary_grace() {
    let arrival = Arrival::default();
    arrival.settle(true, START);
    arrival.uncover(1);
    assert_eq!(arrival.shows(), Shows::Opened);
    assert_eq!(at(&arrival, 2_000), (Shows::Nothing, false));
    assert_eq!(at(&arrival, 2_249), (Shows::Nothing, false));
    assert_eq!(at(&arrival, 2_250), (Shows::Loading, false));
}
