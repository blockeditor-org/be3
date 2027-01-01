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

    let close = test.rect_of("demo.windows.close").center();
    for pressed in [true, false] {
        let press = Input::PointerButton {
            pos: close,
            button: beui::PointerButton::Primary,
            pressed,
        };
        test.frame_in(notes, vec![Input::PointerMoved(close), press]);
    }
    assert_eq!(windows(&mut test), [], "a window closes itself");

    for _ in 0..2 {
        test.simulate(|system, app| system.focus(app, WindowId::MAIN));
        test.click("demo.windows.open");
        settle(&mut test);
    }
    let opened = windows(&mut test);
    let titles: Vec<_> = opened.iter().map(|(_, title)| title.as_deref()).collect();
    assert_eq!(titles, [Some("Pictures 2"), Some("Files 3")]);
    test.snapshot("the_windows_page_with_two_windows_open");

    test.simulate(|system, app| {
        for (window, _) in &opened {
            system.close(app, *window);
        }
    });
    assert_eq!(windows(&mut test), [], "the person closes the others");
}
