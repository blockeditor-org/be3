use super::*;

#[test]
fn reverting_a_display_turned_off_turns_it_back_on() {
    let mut guard = showing(office_monitor(), saved(Some(slow())));
    let off = with(saved(Some(slow())), MONITOR, |display| {
        display.used = DisplayUse::Off;
    });
    assert!(
        !guard.take(off.clone()),
        "turning a display off waits to be kept"
    );
    assert!(guard.asking());

    assert_eq!(guard.revert(), change(&off, &saved(Some(slow()))));
    assert_eq!(guard.applied(), &saved(Some(slow())));
    assert!(!guard.asking());
}
