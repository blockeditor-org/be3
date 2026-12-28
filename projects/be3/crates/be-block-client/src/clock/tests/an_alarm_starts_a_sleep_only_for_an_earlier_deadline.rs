use super::*;

/// A deadline that moves later is waited for with the sleep under way, which a guest starts and
/// ends with a call to its host each, and still passes only once it is reached.
#[test]
fn an_alarm_starts_a_sleep_only_for_an_earlier_deadline() {
    let clock = Clock::manual();
    let mut alarm = Alarm::new(clock.clone());
    let mut passed = |at: u64| {
        let ready = std::pin::pin!(alarm.passed(Some(Duration::from_secs(at))))
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_ready();
        (ready, alarm.set.as_ref().map(|(at, _)| at.as_secs()))
    };

    assert_eq!(passed(10), (false, Some(10)));
    assert_eq!(passed(20), (false, Some(10)), "later keeps the sleep");
    assert_eq!(passed(5), (false, Some(5)), "earlier starts one");
    clock.advance(Duration::from_secs(5));
    assert_eq!(
        passed(30),
        (false, Some(30)),
        "it ended before what is waited for"
    );
    clock.advance(Duration::from_secs(25));
    assert_eq!(passed(30), (true, None));
}
