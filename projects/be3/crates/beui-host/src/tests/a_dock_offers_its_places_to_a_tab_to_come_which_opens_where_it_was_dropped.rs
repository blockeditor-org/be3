use super::*;
use crate::PointerId;
use crate::dock::{DockPane, DockTab, Docking, DockingLayout};
use crate::dock_host::styled::DockHostLayout;
use crate::drag::{DragPoint, Driver};
use crate::native::with_reactive_scope;
use beui::unstyled::drag_board;

#[test]
fn a_dock_offers_its_places_to_a_tab_to_come_which_opens_where_it_was_dropped() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let host = DockHostLayout::new();
    let tabs = create_signal(vec![1u64, 2]);
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost layout=host>
                <Docking layout focus=1u64>
                    <DockPane id="editors">
                        <ForEach value={tabs}>|id: u64|
                            <DockTab id title={format!("Tab {id}")}>
                                <Frame @test_id={format!("body.{id}")} />
                            </DockTab>
                        </ForEach>
                    </DockPane>
                </Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let order = |node: NodeId| {
        crate::native::with_document(|document| {
            (document.paint_order(node), document.window_of(node))
        })
    };
    let point = |at: Pos2| {
        DragPoint::at(at, Modifiers::NONE)
            .in_window(crate::WindowId::MAIN)
            .by(PointerId::Arriving)
    };
    // Carries one over `at`, and drops it there: the place, if it has one there.
    let carries = |harness: &mut Harness, at: Pos2| {
        let carry = with_reactive_scope(harness.document_mut(), || {
            let carry = host.carry_new("Tab 3".to_owned()).expect("a dock shows");
            let board = drag_board();
            let carry = board.lift(carry, point(at)).expect("it is lifted");
            board.track(point(at), &order);
            carry
        });
        harness.settle();
        let place = with_reactive_scope(harness.document_mut(), || {
            let chosen = drag_board().frame(carry).and_then(|frame| frame.chosen);
            drag_board().release(PointerId::Arriving, false, &order);
            let place = host.landed();
            assert_eq!(place.is_some(), chosen.is_some());
            place
        });
        harness.settle();
        place
    };
    let whole = harness.rect(harness.find("body.1"));
    let before = host.state().get_untracked();
    assert_eq!(
        carries(&mut harness, whole.center()),
        None,
        "the page takes what is dropped on it itself"
    );
    let edge = pos2(whole.right() - 6.0, whole.center().y);
    let place = carries(&mut harness, edge);
    assert_eq!(
        host.state().get_untracked(),
        before,
        "nothing is there until it opens"
    );
    let place = place.expect("an edge has a place");
    layout.land(&3, place);
    tabs.set(vec![1, 3, 2]);
    harness.settle();
    let (first, third) = (
        harness.rect(harness.find("body.1")),
        harness.rect(harness.find("body.3")),
    );
    assert!(third.left() > first.right(), "it opens beside the pane");

    layout.land(&2, place);
    harness.settle();
    assert_eq!(
        host.state().with_untracked(|state| state.all_tabs().len()),
        3,
        "a place is for one tab"
    );
}
