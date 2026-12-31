use super::*;

/// What is saved of a dock is not changed by its width.
#[test]
fn a_first_page_shown_on_a_narrow_dock_shows_there_again_after_it_was_wider() {
    let mut dock = beside(NARROW);
    dock.shows(DOCUMENT);
    dock.shows(HOME);
    assert_eq!(dock.ids(), [HOME]);
    let kept = dock.layout.snapshot();

    dock.sized(MEDIUM);
    assert_eq!(dock.ids(), [DOCUMENT]);
    assert_eq!(
        dock.layout.focused(),
        Some(DOCUMENT),
        "what is seen has the focus"
    );
    assert!(dock.layout.snapshot() == kept);
    dock.sized(NARROW);
    assert_eq!(dock.ids(), [HOME]);
    assert!(dock.layout.snapshot() == kept);

    dock.sized(MEDIUM);
    dock.press(BUTTON);
    assert_eq!(dock.ids(), [HOME, DOCUMENT]);
    dock.sized(WIDE);
    dock.sized(MEDIUM);
    assert_eq!(dock.ids(), [DOCUMENT], "laid over only once asked for");
}
