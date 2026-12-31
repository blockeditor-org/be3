use super::*;
use be_sdk_beui::be_block_content::EditorView;

/// Opens the example in the view block it had, which keeps `held`.
fn opened(host: &Host, held: EditorViewContent) -> BeuiTest<PanZoomRoot> {
    let view = Uuid::from_u128(7);
    host.set_view_block(Some(view));
    let mut test = BeuiTest::new(open(host, Uuid::from_u128(1)));
    test.hold(Some(view), held);
    test.run();
    test
}

#[test]
fn a_view_that_was_moved_is_where_it_was_once_opened_again() {
    let host = Host::default();
    host.set_editable(true);
    let mut test = opened(&host, EditorView::document(Some(Uuid::from_u128(1))));
    test.scroll("pan_zoom.stage", Vec2::new(-40.0, -70.0));
    test.zoom("pan_zoom.card.1", 1.4);
    let moved = test.rect_of("pan_zoom.card.1");
    let held = test.kept_view(Some(Uuid::from_u128(7)));

    let mut test = opened(&host, held);
    assert_eq!(
        test.rect_of("pan_zoom.card.1"),
        moved,
        "it shows there from its first frame"
    );

    test.click("editor.zoom_fit");
    test.settle();
    assert_eq!(test.label("editor.zoom"), "65%");
    let held = test.kept_view(Some(Uuid::from_u128(7)));
    let test = opened(&host, held);
    assert_eq!(
        test.label("editor.zoom"),
        "65%",
        "and follows its fit again"
    );
}
