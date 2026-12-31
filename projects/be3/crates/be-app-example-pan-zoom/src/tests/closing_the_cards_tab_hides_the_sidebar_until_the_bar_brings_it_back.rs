use super::*;

#[test]
fn closing_the_cards_tab_hides_the_sidebar_until_the_bar_brings_it_back() {
    let mut test = editor();
    let docked = test.rect_of("pan_zoom.stage");
    assert!(test.shown("pan_zoom.title"));
    assert!(!test.shown("pan_zoom.show_sidebar"));

    assert!(
        test.shown("dock.sidebar.close"),
        "the sidebar whose every tab is closable is closable too"
    );
    test.click("dock.tab.cards.close");

    assert!(!test.shown("pan_zoom.title"));
    assert!(test.shown("pan_zoom.show_sidebar"));
    assert!(
        test.shown("editor.zoom_in"),
        "the zoom bar stays over the stage"
    );
    assert_eq!(test.rect_of("pan_zoom.stage"), test.rect());
    test.snapshot("closing_the_cards_tab_hides_the_sidebar_until_the_bar_brings_it_back");

    test.click("pan_zoom.show_sidebar");

    assert!(test.shown("pan_zoom.title"));
    assert!(!test.shown("pan_zoom.show_sidebar"));
    assert_eq!(test.rect_of("pan_zoom.stage"), docked);
}
