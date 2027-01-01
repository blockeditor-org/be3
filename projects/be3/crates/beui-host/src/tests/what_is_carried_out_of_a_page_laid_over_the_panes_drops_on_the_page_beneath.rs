use super::*;

#[test]
fn what_is_carried_out_of_a_page_laid_over_the_panes_drops_on_the_page_beneath() {
    let mut dock = beside(MEDIUM);
    dock.shows(DOCUMENT);
    dock.lifted.set(vec![FOLDER]);
    dock.press(BUTTON);
    assert_eq!(dock.ids(), [HOME, DOCUMENT]);
    let order = |node: NodeId| {
        crate::native::with_document(|document| {
            (document.paint_order(node), document.window_of(node))
        })
    };
    let point = |at: Pos2| {
        DragPoint::at(at, Modifiers::NONE)
            .in_window(crate::WindowId::MAIN)
            .by(crate::PointerId::Arriving)
    };
    let host = dock.host;
    let from = pos2(100.0, 200.0);
    let carry = with_reactive_scope(dock.harness.document_mut(), || {
        let carry = host.carry_lifted(FOLDER).expect("it was lifted");
        drag_board().lift(carry, point(from)).expect("lifted")
    });
    for (to, up) in [
        (pos2(200.0, 260.0), true),
        (pos2(400.0, 300.0), false),
        (pos2(MEDIUM.x - 6.0, 300.0), false),
        (pos2(100.0, 200.0), false),
        (pos2(MEDIUM.x - 6.0, 300.0), false),
    ] {
        with_reactive_scope(dock.harness.document_mut(), || {
            drag_board().track(point(to), &order)
        });
        dock.harness.settle();
        assert_eq!(dock.ids().contains(&HOME), up, "at {to:?}");
    }
    with_reactive_scope(dock.harness.document_mut(), || {
        let frame = drag_board().frame(carry).expect("it is carried still");
        assert!(frame.chosen.is_some(), "the page's edge takes it");
        drag_board().release(crate::PointerId::Arriving, false, &order);
    });
    dock.harness.settle();
    assert_eq!(dock.folders.get_untracked(), [FOLDER], "it opens there");
}
