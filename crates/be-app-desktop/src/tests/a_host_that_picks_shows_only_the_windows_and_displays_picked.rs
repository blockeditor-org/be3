use be_sdk_beui::beui::PointerButton;
use be_sdk_beui::{PickableWindow, PickableWindowsWatch, PicksWindowsWatch};

use super::*;

fn pickable(id: u64, kind: WindowKind, title: &str) -> PickableWindow {
    PickableWindow {
        id,
        kind,
        title: title.to_owned(),
        program_id: String::new(),
    }
}

#[test]
fn a_host_that_picks_shows_only_the_windows_and_displays_picked() {
    let mut fixture = Fixture::new();
    fixture.settle();
    assert!(
        !fixture.test.shown("desktop.pick"),
        "where every window is the host's own (Linux), there is nothing to pick"
    );

    fixture.test.set_watched::<PicksWindowsWatch>(&true);
    fixture.settle();
    assert!(
        fixture.test.shown("desktop.pick"),
        "a host that shows only what is picked (Windows) offers to add a window or display"
    );
    assert!(fixture.test.shown("desktop.windows.none"));
    assert!(
        !fixture.test.watches::<PickableWindowsWatch>(),
        "and asks for nothing to be listed until the person opens it"
    );
    fixture
        .test
        .snapshot("a_desktop_that_picks_with_nothing_shown");

    fixture.test.click("desktop.pick");
    fixture.settle();
    assert!(
        fixture.test.watches::<PickableWindowsWatch>(),
        "opening the picker is what makes the host list"
    );
    fixture.test.set_watched::<PickableWindowsWatch>(&vec![
        pickable(1, WindowKind::Display, "DELL U2720Q"),
        pickable(2, WindowKind::Window, "Notes — shopping.txt"),
        pickable(3, WindowKind::Window, "Terminal"),
    ]);
    fixture.settle();
    assert!(fixture.says("DELL U2720Q") && fixture.says("Terminal"));
    fixture.test.snapshot("the_window_and_display_picker");

    fixture.test.click("desktop.pick.2");
    fixture.settle();
    assert_eq!(
        fixture
            .test
            .take_host_calls(be_sdk_test::requested::pick_window),
        [(2, None)],
        "a row picks its window"
    );
    assert!(
        !fixture.test.watches::<PickableWindowsWatch>(),
        "and closes the picker, so the host stops listing"
    );

    fixture.show_windows(&[notes(2)]);
    fixture.settle();
    assert!(
        fixture.window_rect(2).is_some(),
        "the window picked shows at once"
    );

    fixture
        .test
        .click_with("desktop.windows.2", PointerButton::Secondary);
    fixture.settle();
    fixture.test.click("desktop.windows.2.unpick");
    fixture.settle();
    assert_eq!(
        fixture
            .test
            .take_host_calls(be_sdk_test::requested::unpick_window),
        [HostWindowId(2)],
        "its chip's menu stops showing it"
    );
    fixture.show_windows(&[]);
    fixture.settle();
    assert!(
        !fixture.test.shown("desktop.windows.2"),
        "and once the host lets it go, no placeholder stays behind"
    );
}
