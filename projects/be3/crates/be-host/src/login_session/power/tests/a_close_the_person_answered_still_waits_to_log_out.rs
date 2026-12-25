use super::*;

/// The root's Close (the person answered) or the shell closing itself in a login session still
/// logs out first, and closes once the session's programs did.
#[test]
fn a_close_the_person_answered_still_waits_to_log_out() {
    let mut control = Recorder::default();
    control.windows = 1;
    let mut power = Power::default();
    power.log_in();
    assert!(!power.close(&mut control));
    assert_eq!(
        power.availability().ending,
        Some(SessionEnd::LogOut),
        "closing logs out"
    );

    power.frame(&mut control);
    control.windows = 0;
    power.frame(&mut control);
    assert!(
        power.close(&mut control),
        "once the programs closed, the answered close goes through"
    );
}
