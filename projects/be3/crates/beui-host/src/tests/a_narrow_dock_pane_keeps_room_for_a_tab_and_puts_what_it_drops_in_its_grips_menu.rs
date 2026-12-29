use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockingLayout, SplitSize, dock_menu};
use crate::icons::ICON_X;
use crate::reactive::*;

/// The dock with a pane `width` wide on the right, whose page pins three icons.
fn harness(width: f32) -> Harness {
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=2u64>
                    <DockSplit id="split" size={SplitSize::Second(width)}>
                        <DockPane id="left">
                            <DockTab id=1u64 title="Files">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockPane id="right">
                            <DockTab
                                id=2u64
                                title="Notes"
                                icon={Some(ICON_X)}
                                on_close={|| {}}
                                content={|| {
                                    let pins = ["undo", "redo", "find"].map(|name| {
                                        Action::new(name, name, || {})
                                            .glyph(ICON_X)
                                            .pin(Pin::Icon)
                                            .detached()
                                    });
                                    let rename = Action::new("rename", "rename", || {}).detached();
                                    let menu = pins.iter().chain([&rename]);
                                    let menu: Vec<_> = menu.map(MenuNode::action).collect();
                                    dock_menu(create_memo(move || menu.clone()));
                                    view! {
                                        <Frame />
                                    }
                                }}
                            />
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    Harness::sized(document, WIDE_VIEWPORT)
}

#[test]
fn a_narrow_dock_pane_keeps_room_for_a_tab_and_puts_what_it_drops_in_its_grips_menu() {
    for (width, pins) in [(350.0, 3), (260.0, 1), (120.0, 0)] {
        for pointer in [MainPointer::Fine, MainPointer::Coarse] {
            let _root = crate::reactive::RootScope::new();
            let mut harness = harness(width);
            harness.main_pointer(pointer);
            harness.settle();
            let case = format!("{width} wide, {pointer:?}");
            let shown = |harness: &Harness, id: &str| {
                let node = harness.document().find_test_id(id)?;
                harness.document().node_rect(node)
            };
            let close = shown(&harness, "dock.tab.2.close").expect("its tab closes");
            assert!(
                close.max.x <= WIDE_VIEWPORT.x,
                "{case}: all of its tab is in sight: {close:?}"
            );
            for beside in ["dock.right.pin.undo", "dock.right.menu", "dock.right.close"] {
                let beside = shown(&harness, beside);
                assert_eq!(beside.is_some(), pins > 0, "{case}");
                assert!(
                    beside.is_none_or(|beside| close.max.x <= beside.min.x),
                    "{case}: nothing is over the tab: {close:?} and {beside:?}"
                );
            }
            let held = ["undo", "redo", "find"]
                .iter()
                .filter(|name| shown(&harness, &format!("dock.right.pin.{name}")).is_some());
            assert_eq!(held.count(), pins, "{case}");

            let grip = harness.center(harness.find("dock.grip.right"));
            harness.frame(vec![Input::PointerMoved(grip)]);
            harness.frame(vec![Input::PointerButton {
                pos: grip,
                button: PointerButton::Secondary,
                pressed: true,
            }]);
            harness.settle();
            let root = harness.document().root().expect("the document has a root");
            for item in ["undo", "redo", "find", "rename", "Close all tabs"] {
                assert!(
                    find_text(harness.document(), root, item, Match::Exact).is_some(),
                    "{case}: the grip's menu has {item}"
                );
            }
        }
    }
}
