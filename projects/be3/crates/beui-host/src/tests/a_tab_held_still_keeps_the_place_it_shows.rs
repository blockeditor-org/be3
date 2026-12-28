use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, SplitSize};

/// Two documents side by side in one tab of a session, whose row of tabs is lower than that of the
/// files beside them: anywhere in the other's row, from its top to its bottom, a tab held still for a
/// second is at one place, and lands in that row. So it is on the line under a row, near the corner
/// beneath one, and at either end of the row of a pane below another.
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
                                            <DockTab id=12u64 title="Three">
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
    let carry = |harness: &mut Harness, title: &str, to: Pos2| {
        let from = tab(harness, title).center();
        harness.down(from, PointerButton::Primary);
        let places = hold(harness, to);
        harness.up(to, PointerButton::Primary);
        harness.settle();
        places
    };
    let middle = pos2(WIDE_VIEWPORT.x * 0.65, WIDE_VIEWPORT.y / 2.0);
    let beside = pos2(WIDE_VIEWPORT.x - 60.0, middle.y);
    for y in [2.0, 14.0, 26.0] {
        carry(&mut harness, "Two", beside);
        let (one, two) = (tab(&harness, "One"), tab(&harness, "Two"));
        assert!(two.left() > one.right() + 100.0, "side by side");
        assert_eq!(two.top(), one.top());
        let row = one.center().y - 14.0;
        assert!(
            row > tab(&harness, "Files").bottom(),
            "in a row of their own"
        );

        let at = pos2(tab(&harness, "Three").right() + 40.0, row + y);
        let places = carry(&mut harness, "Two", at);
        assert_eq!(places.len(), 1, "{y} into the row: {places:?}");
        assert!(places[0].is_some());
        let (one, two) = (tab(&harness, "One"), tab(&harness, "Two"));
        assert_eq!(two.top(), one.top());
        assert!(two.left() < one.right() + 100.0, "in the row of the other");
    }

    // Held without being let go, so each is tried from the same arrangement.
    let held = |harness: &mut Harness, at: Pos2| {
        let from = tab(harness, "Three").center();
        harness.down(from, PointerButton::Primary);
        let places = hold(harness, at);
        harness.key(Key::Escape, Modifiers::NONE);
        harness.up(at, PointerButton::Primary);
        harness.settle();
        places
    };
    let steady = |harness: &mut Harness, at: Pos2| {
        let places = held(harness, at);
        assert_eq!(places.len(), 1, "at {at:?}: {places:?}");
        assert!(places[0].is_some(), "a place at {at:?}");
    };
    carry(&mut harness, "Two", beside);
    let two = tab(&harness, "Two");
    let row = two.center().y - 14.0;
    steady(&mut harness, pos2(two.right() + 40.0, row + 28.0));
    for down in [28.5, 34.0, 40.0] {
        steady(&mut harness, pos2(WIDE_VIEWPORT.x - 50.0, row + down));
    }
    // The left line of the documents' pane, whose row is beside the page of the files.
    let line = tab(&harness, "One").left() - 33.0;
    steady(&mut harness, pos2(line, row + 2.0));

    let one = tab(&harness, "One");
    carry(
        &mut harness,
        "Two",
        pos2(one.center().x + 60.0, WIDE_VIEWPORT.y - 60.0),
    );
    let two = tab(&harness, "Two");
    let row = two.center().y - 14.0;
    assert!(row > middle.y - 60.0, "one below the other");
    for y in [0.0, 2.0, 26.75, 28.0] {
        for x in [two.left() + 1.0, WIDE_VIEWPORT.x - 10.0] {
            steady(&mut harness, pos2(x, row + y));
        }
    }
}
