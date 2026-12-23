use super::*;

/// Its programs may be stopped with it, so the desktop hears at once that the session ends, and
/// keeps their places; there is no cancelling it, by the person or by logind's answer to a call.
#[test]
fn a_system_stopping_the_session_ends_it_whatever_is_answered() {
    let mut control = Recorder::default();
    let mut power = power();
    power.stop();
    let ends = |power: &Power, end| {
        let availability = power.availability();
        assert_eq!(availability.ending, Some(end));
        assert!(availability.too_late);
        assert!(!availability.power_off && !availability.log_out);
    };
    ends(&power, SessionEnd::LogOut);
    power.answer(EndingAnswer::Cancel);
    power.frame(&mut control);
    ends(&power, SessionEnd::LogOut);
    assert_eq!(control.closes, 0, "the system stops the programs");

    let mut power = self::power();
    power.request(PowerAction::Restart, &mut control);
    power.frame(&mut control);
    assert!(!power.close(&mut control), "it waits for logind's answer");
    power.stop();
    ends(&power, SessionEnd::Restart);
    power.called(LogindCall::Reboot, Err("late".to_owned()), &mut control);
    ends(&power, SessionEnd::LogOut);
}
