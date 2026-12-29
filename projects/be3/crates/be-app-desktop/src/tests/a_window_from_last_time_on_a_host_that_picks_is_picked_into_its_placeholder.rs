use be_sdk_api::{PickableWindowsWatch, PicksWindowsWatch};
use be_sdk_beui::{PickableWindow};

use super::*;

fn pickable(id: u64, program_id: &str, title: &str) -> PickableWindow {
    PickableWindow {
        id,
        kind: WindowKind::Window,
        title: title.to_owned(),
        program_id: program_id.to_owned(),
    }
}

#[test]
fn a_window_from_last_time_on_a_host_that_picks_is_picked_into_its_placeholder() {
    let mut before = Fixture::new();
    before.settle();
    before.show_windows(&[notes(6)]);
    let saved = before.saved();
    let tab = before.tab_of(6);

    let mut resumed = Fixture::resumed(saved);
    resumed.test.set_watched::<PicksWindowsWatch>(&true);
    resumed.settle();
    resumed
        .test
        .click(format!("desktop.windows.placeholder.{tab}"));
    resumed.settle();
    assert!(
        resumed.says("is not shown") && !resumed.says("is not running"),
        "where windows are picked, the program is likely running, just not shown"
    );
    let open = format!("workspace.placeholder.{tab}.pick");
    assert!(
        !resumed.test.watches::<PickableWindowsWatch>(),
        "nothing is listed until asked"
    );
    resumed.test.click(&open);
    resumed.settle();
    assert!(resumed.test.watches::<PickableWindowsWatch>());
    resumed.test.set_watched::<PickableWindowsWatch>(&vec![
        pickable(3, "org.example.Notes", "Shopping list"),
        pickable(4, "foot", "Terminal"),
    ]);
    resumed.settle();
    assert!(
        resumed.says("Its program's windows") && resumed.says("Other windows"),
        "its own program's windows come first"
    );
    resumed
        .test
        .snapshot("a_placeholder_offering_its_programs_windows_to_pick");

    resumed.test.click(format!("{open}.3"));
    resumed.settle();
    assert_eq!(
        resumed
            .test
            .take_host_calls(be_sdk_test::requested::pick_window),
        [(3, Some(tab))],
        "the window picked answers the tab's launch, so it fills the placeholder"
    );
    assert!(
        !resumed.test.watches::<PickableWindowsWatch>(),
        "and the list closes"
    );
}
