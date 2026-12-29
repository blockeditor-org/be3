use super::*;
use beui::{BackEdge, BackGesture};

const PAGE: &str = "demo.new.location.back";

/// The page follows the finger; called off it comes back, and let go it leaves the menu, whose sheet
/// stays open.
#[test]
fn a_back_swipe_carries_a_menu_page_out_of_its_sheet_or_lets_it_back() {
    let mut test = menu_in_a_sheet();
    tap_on(&mut test, "demo.new.location");
    test.settle();
    let rest = test.rect_of(PAGE).left();
    let start = BackGesture::Started {
        edge: BackEdge::Left,
    };

    test.frame(vec![Input::Back(start)]);
    test.frame(vec![Input::Back(BackGesture::Progressed(0.5))]);
    let held = test.rect_of(PAGE).left();
    assert!(held > rest, "it follows the finger: {held}");
    // It takes no presses before the finger lets go, so it is not `shown`.
    let menu = test.document().find_test_id("demo.new.location");
    let beneath = menu.and_then(|menu| test.document().node_rect(menu));
    assert!(beneath.is_some(), "the menu shows beneath it");
    test.frame(vec![Input::Back(BackGesture::Cancelled)]);
    test.settle();
    assert_eq!(test.rect_of(PAGE).left(), rest);

    test.frame(vec![Input::Back(start)]);
    test.frame(vec![Input::Back(BackGesture::Progressed(0.5))]);
    test.frame(vec![Input::Back(BackGesture::Invoked)]);
    test.settle();
    assert!(!test.shown(PAGE), "it went");
    assert!(
        test.shown("demo.new.location") && test.shown("sheet.handle"),
        "and the menu is open"
    );
}
