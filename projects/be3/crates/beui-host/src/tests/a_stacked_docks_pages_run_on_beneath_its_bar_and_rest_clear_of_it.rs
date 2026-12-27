use super::*;

/// A scroll in a page reaches the window's top, beneath the bar, and what it scrolls starts below it,
/// in the page at the bottom of the stack as in one that slid in over it.
#[test]
fn a_stacked_docks_pages_run_on_beneath_its_bar_and_rest_clear_of_it() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(false);
    let page = |id: u64| {
        view! {
            <styled::Scroll @test_id={format!("scroll.{id}")}>
                <Frame height=2000.0 @test_id={format!("rows.{id}")} />
            </styled::Scroll>
        }
    };
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">{page(1)}</DockTab>
                        <Show value={open}>
                            <DockTab id=2 title="Page">{page(2)}</DockTab>
                        </Show>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    for id in [1, 2] {
        let bar = harness.rect(harness.find("dock.stack"));
        let scroll = harness.rect(harness.find(&format!("scroll.{id}")));
        assert_eq!(scroll.min.y, 0.0, "it reaches the top");
        assert_eq!(scroll.max.y, VIEWPORT.y);
        let rows = harness.rect(harness.find(&format!("rows.{id}")));
        assert!(rows.min.y > bar.max.y, "{rows:?} starts clear of {bar:?}");
        assert!(bar.min.x > 0.0 && bar.max.x < VIEWPORT.x, "{bar:?} floats");
        open.set(true);
        harness.settle();
    }
}
