use super::*;
use crate::PointerId;
use crate::dock::{DockLiftedTab, DockPane, DockTab, Docking, DockingLayout};
use crate::dock_host::styled::DockHostLayout;
use crate::drag::{DragPoint, Driver};
use crate::native::with_reactive_scope;
use beui::unstyled::drag_board;

/// What it is over further in may take it itself.
#[test]
fn a_lifted_document_goes_to_a_stacked_docks_halves_by_their_edges_alone() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let host = DockHostLayout::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost layout=host>
                <Docking layout focus=1u64>
                    <DockPane id="editors">
                        <DockTab id=1u64 title="One">
                            <Frame @test_id="body.1" />
                        </DockTab>
                        <DockTab id=2u64 title="Two">
                            <Frame @test_id="body.2" />
                        </DockTab>
                    </DockPane>
                    <DockLiftedTab id=2u64 lifted=7 title="Two" on_open={|| ()} />
                </Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, PHONE_VIEWPORT);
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
    // Whether it goes where it is held at `at`, dropped there if so.
    let drops = |harness: &mut Harness, at: Pos2| {
        with_reactive_scope(harness.document_mut(), || {
            let carry = host.carry_lifted(7).expect("the shell said which");
            drag_board().lift(carry, point(at)).expect("lifted");
            drag_board().track(point(at), &order);
        });
        harness.settle();
        let shown = harness.document().find_test_id("dock.drop").is_some();
        with_reactive_scope(harness.document_mut(), || {
            drag_board().release(PointerId::Arriving, false, &order);
        });
        harness.settle();
        shown
    };
    let alone = harness.rect(harness.find("body.1"));
    let quarter = pos2(alone.center().x, alone.bottom() - alone.height() / 4.0);
    assert!(!drops(&mut harness, quarter));
    assert!(drops(
        &mut harness,
        pos2(alone.center().x, alone.bottom() - 6.0)
    ));
    let one = harness.rect(harness.find("body.1"));
    let two = harness.rect(harness.find("body.2"));
    assert!(one.bottom() <= two.top(), "{one:?} {two:?}");
    assert!(
        !drops(&mut harness, one.center()),
        "nor does it take what is dropped on the page in the other half"
    );
}
