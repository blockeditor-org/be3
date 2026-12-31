use super::*;

/// Beside them on a wide dock, over them when asked on a narrower one, and one at a time on a phone, the
/// pages stay those they were, where they were scrolled to and with what was typed.
#[test]
fn a_first_page_stands_beside_the_panes_or_over_them_or_beneath_its_tab_by_the_docks_width() {
    let mut dock = beside(WIDE);
    dock.shows(DOCUMENT);
    dock.press("field.1");
    dock.harness.type_text("typed");
    dock.shows(HOME);
    dock.goes_into_a_folder();
    assert_eq!(dock.ids(), [HOME, FOLDER]);
    assert_eq!(dock.pages()[0].1, 0.0);
    assert!(!dock.has_button(), "it stands beside the panes");

    let (home, folder) = (dock.harness.find("rows.1"), dock.harness.find("rows.4"));
    let tops = [dock.rows(HOME), dock.rows(FOLDER)];
    for rows in [home, folder] {
        let at = dock.harness.rect(rows).left_top() + vec2(40.0, 40.0);
        dock.harness
            .scroll_at(at, vec2(0.0, -120.0), Modifiers::NONE);
        dock.harness.settle();
    }
    let scrolled = [dock.rows(HOME), dock.rows(FOLDER)];
    assert!(scrolled[0] < tops[0] && scrolled[1] < tops[1]);
    let built = dock.built.get_untracked();

    dock.sized(MEDIUM);
    assert_eq!(dock.ids(), [FOLDER]);
    assert!(dock.has_button());
    dock.sized(NARROW);
    assert_eq!(dock.ids(), [FOLDER]);
    dock.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    dock.harness.settle();
    assert_eq!(
        dock.ids(),
        [HOME],
        "a folder opened from it goes back there"
    );
    assert_eq!(dock.folders.get_untracked(), Vec::<u64>::new());

    dock.sized(MEDIUM);
    assert_eq!(
        dock.ids(),
        [PLACES],
        "its tab has the page of its own again"
    );
    dock.sized(NARROW);
    assert_eq!(dock.ids(), [HOME], "which is the first page here");
    dock.sized(WIDE);
    assert_eq!(dock.ids(), [HOME, PLACES]);
    assert_eq!(dock.rows(HOME), scrolled[0]);
    assert!(dock.typed());
    let mut were = built;
    were.extend(
        dock.built
            .get_untracked()
            .iter()
            .filter(|id| **id == PLACES),
    );
    were.sort();
    were.dedup();
    let mut now = dock.built.get_untracked();
    now.sort();
    assert_eq!(now, were, "each page is built once");
}
