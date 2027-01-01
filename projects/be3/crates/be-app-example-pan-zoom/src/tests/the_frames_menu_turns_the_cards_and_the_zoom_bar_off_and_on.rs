use super::*;

fn ticked(test: &BeuiTest<PanZoomRoot>, id: &str) -> bool {
    test.menu_entry(id).checked == Some(true)
}

/// The example only names them: its dock lists them in the menu, which the phone's and the palette
/// take theirs from.
#[test]
fn the_frames_menu_turns_the_cards_and_the_zoom_bar_off_and_on() {
    let mut test = editor().with_top_bar();
    let docked = test.rect_of("pan_zoom.stage");
    assert!(
        !test.shown("dock.tab.cards.close"),
        "a pane that starts shown has no close button"
    );
    assert!(ticked(&test, "dock.show.cards") && ticked(&test, "dock.show.zoom"));
    assert_eq!(test.menu_entry("dock.show.cards").label, "Cards");
    assert_eq!(test.menu_entry("dock.show.zoom").label, "Zoom bar");
    assert_eq!(test.described_action("dock.show.cards").label, "Show Cards");
    assert_eq!(
        test.described_action("dock.show.zoom").label,
        "Show Zoom bar"
    );

    test.run_action("dock.show.cards");
    test.settle();
    assert!(!test.shown("pan_zoom.title") && !ticked(&test, "dock.show.cards"));
    assert_eq!(
        test.rect_of("pan_zoom.stage").width(),
        test.rect().width(),
        "the stage takes the room of the cards"
    );
    test.snapshot("the_cards_turned_off_from_the_frames_menu");

    test.run_action("dock.show.zoom");
    test.settle();
    assert!(!test.shown("editor.zoom_bar") && !ticked(&test, "dock.show.zoom"));

    test.run_action("dock.show.cards");
    test.run_action("dock.show.zoom");
    test.settle();
    assert!(test.shown("pan_zoom.title") && test.shown("editor.zoom_bar"));
    assert!(ticked(&test, "dock.show.cards") && ticked(&test, "dock.show.zoom"));
    assert_eq!(test.rect_of("pan_zoom.stage"), docked);
}
