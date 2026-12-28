use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, SplitSize};

/// The files and the documents of a session in a window of the desktop's: a document put beside
/// another is carried back onto that one's tab, and lands beside it, not beside the session.
#[test]
fn a_tab_split_off_in_a_nested_dock_goes_back_onto_the_bar_it_left() {
    let _root = crate::reactive::RootScope::new();
    let host = NodeRef::new();
    let document = build_node({
        let host = host.clone();
        move || {
            view! {
                <dock_host::styled::DockHost @node_ref=&host>
                    <dock::Docking>
                        <DockPane id="sessions">
                            <DockTab id=1u64 title="Session">
                                <dock::Docking>
                                    <DockSplit id="root" size={SplitSize::Fraction(0.3)}>
                                        <DockPane id="files" locked=true>
                                            <DockTab id=9u64 title="Files">
                                                <Frame />
                                            </DockTab>
                                        </DockPane>
                                        <DockPane id="editors" locked=true>
                                            <DockTab id=10u64 title="One">
                                                <dock::Docking>
                                                    <DockPane id="page" stage=true>
                                                        <DockTab id=20u64 title="Page">
                                                            <Frame />
                                                        </DockTab>
                                                    </DockPane>
                                                </dock::Docking>
                                            </DockTab>
                                            <DockTab id=11u64 title="Two">
                                                <dock::Docking>
                                                    <DockPane id="page" stage=true>
                                                        <DockTab id=20u64 title="Page">
                                                            <Frame />
                                                        </DockTab>
                                                    </DockPane>
                                                </dock::Docking>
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
        "dock.grip.joined:1/editors",
        "Locked",
    );
    harness.settle();
    let tab = |harness: &Harness, title: &str| {
        harness.rect(dock_tab(harness.document(), host.get(), title))
    };
    let carry = |harness: &mut Harness, by: &[Pos2]| {
        let from = tab(harness, "Two").center();
        harness.down(from, PointerButton::Primary);
        for at in by {
            harness.frame(vec![Input::PointerMoved(*at)]);
            harness.frames_to_settle();
        }
        harness.up(by[by.len() - 1], PointerButton::Primary);
        harness.settle();
    };
    let middle = pos2(WIDE_VIEWPORT.x * 0.6, WIDE_VIEWPORT.y / 2.0);
    let edge = pos2(WIDE_VIEWPORT.x - 32.0, WIDE_VIEWPORT.y / 2.0);
    carry(&mut harness, &[middle, edge]);
    let (one, two) = (tab(&harness, "One"), tab(&harness, "Two"));
    assert!(two.left() > one.right() + 100.0, "side by side");
    assert_eq!(two.top(), one.top());

    carry(
        &mut harness,
        &[one.center() + vec2(200.0, 0.0), one.center()],
    );
    let one = tab(&harness, "One");
    assert_eq!(
        tab(&harness, "Two").top(),
        one.top(),
        "in the row of the other document"
    );
    assert!(
        tab(&harness, "Session").bottom() < one.top(),
        "not in the session's"
    );

    let beside = tab(&harness, "Session").center() + vec2(200.0, 0.0);
    carry(&mut harness, &[beside]);
    assert_eq!(
        tab(&harness, "Two").top(),
        tab(&harness, "Session").top(),
        "carried out of the session"
    );
    // Its row is shown again by the session's tab.
    harness.click(tab(&harness, "Session").center());
    harness.settle();
    let one = tab(&harness, "One").center();
    carry(&mut harness, &[one + vec2(200.0, 0.0), one]);
    assert_eq!(
        tab(&harness, "Two").top(),
        tab(&harness, "One").top(),
        "and back in"
    );
}
