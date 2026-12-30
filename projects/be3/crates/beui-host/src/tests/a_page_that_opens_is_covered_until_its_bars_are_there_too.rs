use super::*;
use dock::{DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab};

/// What has yet to open until `whole` holds.
#[component]
fn Opens(whole: Signal<bool>) -> NodeId {
    dock_opening(create_memo(move || !whole.get()));
    view! {
        <Frame />
    }
}

/// A page and its bar may open in either order: whichever does first waits for the other.
#[test]
fn a_page_that_opens_is_covered_until_its_bars_are_there_too() {
    for bar_first in [false, true] {
        let _root = crate::reactive::RootScope::new();
        let open = create_signal(false);
        let [page, bar] = std::array::from_fn(|_| create_signal(false));
        let document = build_node(move || {
            let over = DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center);
            view! {
                <dock_host::styled::DockHost>
                    <dock::Docking layout={DockingLayout::<u64>::new()} focus=FILES>
                        <DockPane id="tabs">
                            <DockTab id=FILES title="Files">
                                <Frame />
                            </DockTab>
                            <Show value={open}>
                                <DockTab id=2u64 title="Page">
                                    <Opens whole=page />
                                </DockTab>
                            </Show>
                        </DockPane>
                        <Show value={open}>
                            <DockBar id=3u64 parent=2u64 placement=over>
                                <Opens whole=bar />
                            </DockBar>
                        </Show>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        });
        let mut harness = Harness::sized(document, VIEWPORT);
        harness.settle();
        let loads = |harness: &Harness| {
            let nodes = harness.accessible();
            nodes.iter().any(|node| node.label() == Some("Opening"))
        };
        open.set(true);
        for _ in 0..100 {
            harness.frame(Vec::new());
            if loads(&harness) {
                break;
            }
        }
        assert!(loads(&harness), "it slid in, and has yet to open");
        let (first, last) = match bar_first {
            true => (bar, page),
            false => (page, bar),
        };
        first.set(true);
        harness.frame(Vec::new());
        assert!(loads(&harness), "bar first: {bar_first}");
        last.set(true);
        harness.frame(Vec::new());
        assert!(!loads(&harness), "bar first: {bar_first}");
    }
}
