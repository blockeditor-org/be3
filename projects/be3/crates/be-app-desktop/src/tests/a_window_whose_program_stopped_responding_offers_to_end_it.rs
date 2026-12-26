use be_sdk_beui::beui::PointerButton;

use super::*;

fn ended(fixture: &mut Fixture) -> Vec<HostWindowId> {
    fixture
        .test
        .take_host_calls(be_sdk_test::requested::end_program)
}

#[test]
fn a_window_whose_program_stopped_responding_offers_to_end_it() {
    let mut fixture = Fixture::new();
    fixture.settle();
    fixture.show_windows(&[notes(1)]);
    fixture
        .test
        .click_with("desktop.windows.1", PointerButton::Secondary);
    fixture.settle();
    assert!(
        !fixture.test.shown("desktop.windows.1.end-program"),
        "a program that answers is only asked to close"
    );
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();

    let hung = TestWindow {
        unresponsive: true,
        note: Some("Click to use this window".to_owned()),
        ..notes(1)
    };
    fixture.show_windows(std::slice::from_ref(&hung));
    assert!(
        fixture.says("Not responding") && !fixture.says("Click to use this window"),
        "its tab says so, before anything else its host says of it"
    );
    fixture
        .test
        .click_with("desktop.windows.1", PointerButton::Secondary);
    fixture.settle();
    fixture.test.snapshot("the_menu_of_a_window_not_responding");
    fixture.test.click("desktop.windows.1.end-program");
    fixture.settle();
    assert_eq!(ended(&mut fixture), [], "it asks first");
    fixture.test.snapshot("asking_to_end_a_program");
    fixture.test.click("workspace.end-program.cancel");
    fixture.settle();
    assert_eq!(ended(&mut fixture), [], "and Cancel ends nothing");

    fixture
        .test
        .click_with("desktop.windows.1", PointerButton::Secondary);
    fixture.settle();
    fixture.test.click("desktop.windows.1.end-program");
    fixture.settle();
    fixture.show_windows(&[notes(1)]);
    assert!(
        !fixture.test.shown("workspace.end-program.end"),
        "a program that answers meanwhile takes the question away"
    );
    fixture.show_windows(&[hung]);
    assert!(
        !fixture.test.shown("workspace.end-program.end"),
        "which does not come back by itself"
    );

    fixture
        .test
        .click_with("desktop.windows.1", PointerButton::Secondary);
    fixture.settle();
    fixture.test.click("desktop.windows.1.end-program");
    fixture.settle();
    fixture.test.click("workspace.end-program.end");
    fixture.settle();
    assert_eq!(ended(&mut fixture), [HostWindowId(1)]);
    assert_eq!(
        fixture.closed_windows(),
        [],
        "ending it is not asking its window to close"
    );
}
