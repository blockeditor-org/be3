use super::*;

#[test]
fn reverting_a_change_leaves_monitors_that_are_not_connected_alone() {
    let mut guard = showing(gaming_monitor(), saved(Some(slow())));
    guard.take(saved(Some(small())));
    let elsewhere = |mode| {
        with(saved(Some(mode)), "HDMI-A-2", |display| {
            display.mode = Some(small());
        })
    };
    assert!(
        !guard.take(elsewhere(small())),
        "the connected monitor still waits"
    );

    assert_eq!(
        guard.revert(),
        change(&elsewhere(small()), &elsewhere(slow())),
        "only the connected monitor is put back"
    );
}
