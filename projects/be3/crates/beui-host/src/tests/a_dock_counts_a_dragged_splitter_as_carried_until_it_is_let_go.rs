use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout};
use crate::dock_host::styled::DockHostLayout;

/// What is placed by the splitter, and whoever keeps the layout, hears where it is once it is let
/// go, as with a window.
#[test]
fn a_dock_counts_a_dragged_splitter_as_carried_until_it_is_let_go() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let host = DockHostLayout::new();
    let document = build_node(move || {
        let tab = |id: u64| {
            view! {
                <DockTab id title={format!("Tab {id}")}>
                    <Frame @test_id={format!("body.{id}")} />
                </DockTab>
            }
        };
        view! {
            <dock_host::styled::DockHost layout=host>
                <Docking layout focus=1u64>
                    <DockSplit id="split">
                        <DockPane id="left">{tab(1)}</DockPane>
                        <DockPane id="right">{tab(2)}</DockPane>
                    </DockSplit>
                </Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let at = harness.center(harness.find("dock.splitter.split"));
    assert!(!host.carries());
    let layout = || host.state().get_untracked();
    let width = |harness: &Harness| harness.rect(harness.find("body.1")).width();

    for ends_by_escape in [true, false] {
        let (before, was) = (layout(), width(&harness));
        harness.down(at, PointerButton::Primary);
        harness.frame(vec![Input::PointerMoved(at + vec2(40.0, 0.0))]);
        harness.frame(Vec::new());
        assert!(host.carries(), "it is dragged");
        assert_eq!(width(&harness), was + 40.0, "and its panes follow");
        assert_eq!(layout(), before, "which nobody else hears of");
        if ends_by_escape {
            harness.key(Key::Escape, Modifiers::NONE);
            assert!(!host.carries(), "and put back");
        }
        harness.up(at + vec2(40.0, 0.0), PointerButton::Primary);
        harness.settle();
        assert!(!host.carries(), "and let go");
        assert_eq!(layout() == before, ends_by_escape);
        let kept = if ends_by_escape { was } else { was + 40.0 };
        assert_eq!(width(&harness), kept);
    }
}
