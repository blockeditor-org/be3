use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, SplitSize};

/// Two documents side by side in one tab of a session, whose row of tabs is lower than that of the
/// files beside them: anywhere in the other's row, from its top to its bottom, a tab held still for a
/// second is at one place, and lands in that row.
#[test]
fn a_tab_held_still_keeps_the_place_it_shows() {
    let _root = crate::reactive::RootScope::new();
    let host = NodeRef::new();
    let document = build_node({
        let host = host.clone();
        move || {
            view! {
                <dock_host::styled::DockHost @node_ref=&host>
                    <dock::Docking>
                        <DockPane id="sessions">
                            <DockTab id=2u64 title="Session">
                                <dock::Docking>
                                    <DockSplit id="root" size={SplitSize::Fraction(0.3)}>
                                        <DockPane id="files" locked=true>
                                            <DockTab id=9u64 title="Files">
                                                <Frame />
                                            </DockTab>
                                        </DockPane>
                                        <DockPane id="editors" locked=true>
                                            <DockTab id=10u64 title="One">
                                                <Frame />
                                            </DockTab>
                                            <DockTab id=11u64 title="Two">
                                                <Frame />
                                            </DockTab>
                                        </DockPane>
                                    </DockSplit>
                                </dock::Docking>
                            </DockTab>
                        </DockPane>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    pick_dock_grip_menu(
        &mut harness,
        host.get(),
        "dock.grip.joined:2/editors",
        "Locked",
    );
    harness.settle();
    let tab = |harness: &Harness, title: &str| {
        harness.rect(dock_tab(harness.document(), host.get(), title))
    };
    let chosen = |harness: &mut Harness| {
        crate::native::with_reactive_scope(harness.document_mut(), || {
            let (_, frame) = drag_board().inspect().expect("the tab is carried");
            frame.chosen
        })
    };
    let hold = |harness: &mut Harness, at: Pos2| {
        harness.frame(vec![Input::PointerMoved(at)]);
        let mut places = vec![chosen(harness)];
        for _ in 0..60 {
            harness.frame(Vec::new());
            places.push(chosen(harness));
        }
        places.dedup();
        places
    };
    let within = pos2(WIDE_VIEWPORT.x - 60.0, WIDE_VIEWPORT.y / 2.0);
    for y in [2.0, 14.0, 26.0] {
        let from = tab(&harness, "Two").center();
        harness.down(from, PointerButton::Primary);
        hold(&mut harness, within);
        harness.up(within, PointerButton::Primary);
        harness.settle();
        let (one, two) = (tab(&harness, "One"), tab(&harness, "Two"));
        assert!(two.left() > one.right() + 100.0, "side by side");
        assert_eq!(two.top(), one.top());
        let row = one.center().y - 14.0;
        assert!(
            row > tab(&harness, "Files").bottom(),
            "in a row of their own"
        );

        let at = pos2(one.right() + 40.0, row + y);
        harness.down(two.center(), PointerButton::Primary);
        let places = hold(&mut harness, at);
        assert_eq!(places.len(), 1, "{y} into the row: {places:?}");
        assert!(places[0].is_some());
        harness.up(at, PointerButton::Primary);
        harness.settle();
        let (one, two) = (tab(&harness, "One"), tab(&harness, "Two"));
        assert_eq!(two.top(), one.top());
        assert!(two.left() < one.right() + 40.0, "in the row of the other");
    }
}
