use super::*;
use crate::PointerId;
use crate::dock::{DockLiftedTab, DockPane, DockTab, Docking, DockingLayout};
use crate::dock_host::styled::DockHostLayout;
use crate::drag::{DragPoint, Driver};
use crate::native::with_reactive_scope;
use beui::unstyled::drag_board;

/// `lifted` says which tab each number is, as the shell does.
#[test]
fn what_an_editor_drags_lands_among_the_tabs_as_the_one_it_is_or_opens() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let host = DockHostLayout::new();
    let tabs = create_signal(vec![1u64, 2]);
    let lifted = create_signal(Vec::<(u64, u64)>::new());
    let asked = create_signal(Vec::<u64>::new());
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
                    <ForEach value={lifted}>|(lifted, id): (u64, u64)|
                        <DockLiftedTab
                            id
                            lifted
                            title={format!("Tab {id}")}
                            on_open={move || asked.update(|asked| asked.push(id))}
                        />
                    </ForEach>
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
    // Carries the one numbered so along `path` and drops it, if the dock takes it there.
    let carries = |harness: &mut Harness, number: u64, path: &[Pos2]| {
        let carry = with_reactive_scope(harness.document_mut(), || {
            let carry = host.carry_lifted(number).expect("the shell said which");
            drag_board().lift(carry, point(path[0])).expect("lifted")
        });
        for at in path {
            with_reactive_scope(harness.document_mut(), || {
                drag_board().track(point(*at), &order)
            });
            harness.settle();
        }
        let takes = with_reactive_scope(harness.document_mut(), || {
            let takes = drag_board().frame(carry).and_then(|frame| frame.chosen);
            drag_board().release(PointerId::Arriving, false, &order);
            takes.is_some()
        });
        harness.settle();
        takes
    };
    let rect = |harness: &mut Harness, id: &str| harness.rect(harness.find(id));
    let panes = || {
        host.state().with_untracked(|state| {
            let leaves = state.tree_leaves(crate::dock::Tree::Surface(state.main()));
            leaves.len()
        })
    };
    lifted.set(vec![(7, 3)]);
    harness.settle();
    assert!(
        with_reactive_scope(harness.document_mut(), || host.carry_lifted(8)).is_none(),
        "nothing is numbered so"
    );
    let whole = rect(&mut harness, "body.1");
    let (left, right) = (whole.left() + 6.0, whole.right() - 6.0);
    let middle = whole.center().y;
    assert!(
        !carries(&mut harness, 7, &[whole.center()]),
        "the page takes what is dropped on it itself"
    );
    assert!(
        !carries(
            &mut harness,
            7,
            &[pos2(right, middle), pos2(right - 24.0, middle)]
        ),
        "and as soon as it leaves the edge"
    );
    assert_eq!(asked.get_untracked(), [0u64; 0]);

    // One that is not open is asked for, and its place stays drawn.
    let before = host.state().get_untracked();
    assert!(carries(&mut harness, 7, &[pos2(right, middle)]));
    assert_eq!(asked.get_untracked(), [3]);
    assert_eq!(host.state().get_untracked(), before, "nothing is there yet");
    let place = rect(&mut harness, "dock.drop");
    assert!(place.left() > whole.center().x - 6.0, "its place is kept");
    // It may fail to open: the place goes.
    lifted.set(Vec::new());
    harness.settle();
    assert_eq!(harness.document().find_test_id("dock.drop"), None);

    lifted.set(vec![(8, 3)]);
    harness.settle();
    assert!(carries(&mut harness, 8, &[pos2(right, middle)]));
    tabs.set(vec![1, 3, 2]);
    lifted.set(Vec::new());
    harness.settle();
    assert!(
        rect(&mut harness, "body.3").left() > rect(&mut harness, "body.1").right(),
        "it opens beside the pane"
    );

    // One that is open moves, and nothing is asked for.
    lifted.set(vec![(9, 3)]);
    harness.settle();
    assert!(
        carries(&mut harness, 9, &[pos2(left, middle)]),
        "the other pane's edge"
    );
    assert_eq!(asked.get_untracked(), [3, 3]);
    assert!(rect(&mut harness, "body.3").right() < rect(&mut harness, "body.1").left());
    assert_eq!(panes(), 2);
    assert!(
        !carries(&mut harness, 9, &[pos2(left, middle)]),
        "alone at its own edge it is where it is"
    );

    // Along the row it is in, its own tab is carried, and there is no second one.
    let tab = |harness: &mut Harness, key: u64| rect(harness, &format!("dock.tab.{key}"));
    lifted.set(vec![(10, 2)]);
    harness.settle();
    let (first, second) = (tab(&mut harness, 1), tab(&mut harness, 2));
    assert!(first.left() < second.left());
    let carry = with_reactive_scope(harness.document_mut(), || {
        let carry = host.carry_lifted(10).expect("the shell said which");
        drag_board().lift(carry, point(second.center()))
    });
    assert!(carry.is_some());
    for at in [second.center(), pos2(first.left() + 2.0, first.center().y)] {
        with_reactive_scope(harness.document_mut(), || {
            drag_board().track(point(at), &order)
        });
        harness.settle();
    }
    let (now, after) = (tab(&mut harness, 2), tab(&mut harness, 1));
    assert_eq!(now.left(), first.left(), "it is where it would go");
    assert_eq!(after.left() - now.right(), second.left() - first.right());
    with_reactive_scope(harness.document_mut(), || {
        drag_board().release(PointerId::Arriving, false, &order);
    });
    harness.settle();
    assert_eq!(tab(&mut harness, 2), now, "and stays there");

    // A tab of several documents that opens lands whole.
    let mut arranged = layout.snapshot().state().clone();
    let id = |key: u64| layout.tab_of(&key).expect("it is open");
    let (third, onto) = (id(3), crate::dock::Entry::Tab(id(1)));
    let (leaf, _) = arranged.locate(onto).expect("it is in a pane");
    let within = crate::dock::DockDrop::Within {
        leaf,
        onto,
        side: crate::dock::Side::Right,
    };
    arranged.drop_entry(crate::dock::Entry::Tab(third), within);
    let keys = [1, 2, 3].map(|key| (key, id(key)));
    let parts = crate::dock::DockingSnapshot::new(arranged, keys).parts();
    let mut parts = parts.into_iter();
    let part = parts.find(|part| part.keys().count() == 2);
    let part = part.expect("the two are documents of one tab");
    tabs.set(vec![2]);
    lifted.set(vec![(11, 3)]);
    harness.settle();
    let whole = rect(&mut harness, "body.2");
    assert!(carries(
        &mut harness,
        11,
        &[pos2(whole.right() - 6.0, whole.center().y)]
    ));
    assert!(host.asks_for(11));
    assert!(!host.asks_for(10), "not each that is dragged");
    layout.put_back(part);
    tabs.set(vec![1, 3, 2]);
    lifted.set(Vec::new());
    harness.settle();
    assert!(!host.asks_for(11));
    let (one, three) = (rect(&mut harness, "body.1"), rect(&mut harness, "body.3"));
    let two = rect(&mut harness, "body.2");
    assert!(two.right() < one.left() && one.right() < three.left());
    assert_eq!(panes(), 2, "both are in the pane it was dropped beside");
}
