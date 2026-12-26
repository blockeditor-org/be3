use super::*;
use beui::pos2;

#[test]
fn changing_the_main_display_waits_to_be_kept() {
    let mut guard = showing(office_monitor(), saved(Some(slow())));
    let moved = with(saved(Some(slow())), MONITOR, |display| {
        display.position = Some(pos2(1920.0, 0.0));
    });
    assert!(
        guard.take(moved.clone()),
        "moving a display in the arrangement applies at once"
    );

    let main = DisplayConfig {
        main: Some(MONITOR.to_owned()),
        ..moved.clone()
    };
    assert!(
        !guard.take(main.clone()),
        "a new main display waits to be kept"
    );
    assert_eq!(guard.revert(), change(&main, &moved));
    assert_eq!(guard.applied(), &moved);
    assert_eq!(guard.keep(), None);
}
