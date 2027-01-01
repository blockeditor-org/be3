use super::*;
use beui::WindowId;

fn windows(test: &mut DocumentTest) -> Vec<(WindowId, Option<String>)> {
    settle(test);
    let windows = test.runner().windows().iter().skip(1);
    let named = windows.map(|window| (window.id, window.state.appearance.title.clone()));
    named.collect()
}

#[test]
fn the_windows_page_opens_names_and_closes_top_level_windows() {
    let (year, month, day) = TODAY;
    let document = alone_document(Date::new(year, month, day), Page::Windows);
    let mut test = DocumentTest::with_top_levels(document, PHONE);
    pointed_at(&mut test, PHONE);
    settle(&mut test);
    test.click("demo.windows.open");
    let opened = windows(&mut test);
    let [(notes, title)] = opened.as_slice() else {
        panic!("it opens one window, not {opened:?}");
    };
    let notes = *notes;
    assert_eq!(title.as_deref(), Some("Notes 1"));
    test.snapshot_window("a_window_the_windows_page_opened", notes);

    test.simulate(|system, app| system.focus(app, WindowId::MAIN));
    test.click("demo.windows.open");
    let opened = windows(&mut test);
    assert_eq!(opened.len(), 2, "each press opens another");
    let pictures = opened[1].0;
    test.snapshot("the_windows_page_with_two_windows_open");

    test.click("demo.windows.close");
    let left = windows(&mut test);
    assert_eq!(left.len(), 1, "a window closes itself");

    test.simulate(|system, app| {
        for window in [notes, pictures] {
            system.close(app, window);
        }
    });
    assert_eq!(windows(&mut test), [], "the person closes the last");
}
