use beui::{BackEdge, BackGesture};

use super::*;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);
const FRAME_LIMIT: usize = 60;

#[test]
fn swiping_back_on_a_phone_shows_the_catalog_behind_the_page() {
    let mut test = demo(PHONE);
    open(&mut test, Page::Buttons);
    assert!(!test.shown("demo.catalog.Buttons"));

    test.frame(vec![
        Input::Back(BackGesture::Started {
            edge: BackEdge::Left,
        }),
        Input::Back(BackGesture::Progressed(1.0)),
    ]);
    assert!(
        test.document()
            .find_test_id("demo.catalog.Buttons")
            .is_some(),
        "the catalog shows behind the page while back is swiped"
    );
    test.snapshot("swiping_back_shows_the_catalog_behind_the_page");

    test.frame(vec![Input::Back(BackGesture::Invoked)]);
    for _ in 0..FRAME_LIMIT {
        if test.document().find_test_id("dock.back").is_none() {
            break;
        }
        test.frame(Vec::new());
    }
    assert!(
        test.document().find_test_id("dock.back").is_none(),
        "back reaches the catalog"
    );
    assert!(test.shown("demo.catalog.Buttons"));
}
