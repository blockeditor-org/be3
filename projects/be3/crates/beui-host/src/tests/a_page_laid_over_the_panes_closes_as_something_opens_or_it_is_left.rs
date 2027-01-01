use super::*;

#[test]
fn a_page_laid_over_the_panes_closes_as_something_opens_or_it_is_left() {
    let mut dock = beside(MEDIUM);
    dock.shows(DOCUMENT);
    dock.press("field.3");
    assert_eq!(dock.ids(), [DOCUMENT]);

    dock.press(BUTTON);
    assert_eq!(dock.ids(), [HOME, DOCUMENT]);
    assert_eq!(dock.pages(), [(HOME, 0.0), (DOCUMENT, dock.pages()[1].1)]);
    assert!(dock.has_focus(HOME));
    dock.harness.key(Key::Escape, Modifiers::NONE);
    dock.harness.settle();
    assert_eq!(dock.ids(), [DOCUMENT]);
    assert!(dock.has_focus(DOCUMENT), "it gives the keyboard back");

    dock.press(BUTTON);
    dock.harness.click(pos2(700.0, 400.0));
    dock.harness.settle();
    assert_eq!(dock.ids(), [DOCUMENT]);

    dock.press(BUTTON);
    dock.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    dock.harness.settle();
    assert_eq!(dock.ids(), [DOCUMENT]);

    dock.press(BUTTON);
    dock.goes_into_a_folder();
    assert_eq!(dock.ids(), [FOLDER]);
    dock.sized(NARROW);
    dock.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    dock.harness.settle();
    assert_eq!(dock.ids(), [HOME], "it was opened from there");
}
