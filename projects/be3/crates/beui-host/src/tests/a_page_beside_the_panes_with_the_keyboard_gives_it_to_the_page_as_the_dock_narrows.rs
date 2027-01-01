use super::*;

/// Its width is the split's, which nothing but dragging that changes.
#[test]
fn a_page_beside_the_panes_with_the_keyboard_gives_it_to_the_page_as_the_dock_narrows() {
    let mut dock = beside(WIDE);
    dock.shows(DOCUMENT);
    let edge = dock.pages()[1].1;
    dock.harness
        .drag_and_rest(pos2(edge, 300.0), pos2(edge + 60.0, 300.0));
    dock.harness.settle();
    let wider = dock.pages()[1].1;
    assert!((wider - edge - 60.0).abs() < 2.0, "{edge} to {wider}");
    dock.press("field.1");
    assert!(dock.has_focus(HOME));
    dock.sized(MEDIUM);
    assert_eq!(dock.ids(), [DOCUMENT]);
    assert!(dock.has_focus(DOCUMENT));
    dock.press(BUTTON);
    assert_eq!(dock.ids(), [HOME, DOCUMENT]);
    let over = dock.harness.rect(dock.harness.find("dock.over"));
    assert!(
        (over.width() - wider).abs() < 6.0,
        "{over:?} beside {wider}"
    );
    dock.sized(NARROW);
    assert_eq!(dock.ids(), [HOME]);
    dock.sized(WIDE);
    assert_eq!(dock.pages()[1].1, wider);
}
