use be_sdk_beui::beui::{Pos2, Rect, Vec2};

use super::*;

#[test]
fn the_ending_toast_waits_for_the_programs_still_open_and_answers() {
    let mut fixture = Fixture::new();
    fixture.settle();
    fixture.allow_power(EVERYTHING);
    fixture.show_windows(&[foot(1), host_window(2, true)]);
    fixture.test.show_on_displays(&[(
        Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
        1.0,
    )]);
    fixture.settle();
    assert!(!fixture.test.shown("toast.0"));

    fixture.allow_power(ending(SessionEnd::LogOut));
    fixture.show_windows(&[host_window(2, true)]);
    // The toast slides in from the side before it rests.
    fixture.test.settle();
    assert!(fixture.test.shown("toast.0"));
    assert!(fixture.says("Logging out"));
    assert!(
        fixture.says("Waiting for Kate to close."),
        "the program asking about unsaved changes is named"
    );
    assert!(fixture.says("Log out now"));
    assert!(
        !fixture.test.shown("toast.0.dismiss"),
        "only its buttons answer it"
    );
    fixture
        .test
        .desk_snapshot("logging_out_waits_for_a_program_still_open", 0);

    fixture.test.click("toast.0.action.now");
    fixture.settle();
    fixture.test.click("toast.0.action.cancel");
    fixture.settle();
    assert_eq!(
        fixture
            .test
            .take_host_calls(be_sdk_test::requested::ending_answer),
        vec![EndingAnswer::EndNow, EndingAnswer::Cancel]
    );

    fixture.allow_power(ending(SessionEnd::PowerOff));
    fixture.show_windows(&[
        foot(3),
        notes(4),
        host_window(2, true),
        host_window(5, false),
    ]);
    assert!(fixture.says("Powering off"));
    assert!(fixture.says("Power off now"));
    assert!(
        fixture.says("Waiting for Foot, Kate and Notes to close."),
        "each program is named once, in the order of its tabs"
    );

    fixture.allow_power(PowerAvailability {
        too_late: true,
        ..ending(SessionEnd::PowerOff)
    });
    fixture.test.settle();
    assert!(
        !fixture.test.shown("toast.0"),
        "the toast goes once the ending can no longer be stopped"
    );
}
