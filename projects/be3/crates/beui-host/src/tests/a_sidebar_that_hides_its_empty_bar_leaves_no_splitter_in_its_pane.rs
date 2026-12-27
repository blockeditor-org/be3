use super::*;
use crate::reactive::*;

#[test]
fn a_sidebar_that_hides_its_empty_bar_leaves_no_splitter_in_its_pane() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(false);
    let document = build_node(move || {
        let layout = dock::DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout>
                    <dock::DockPane id="tabs" vertical=true hide_empty_bar=true>
                        <Show value={open}>
                            <dock::DockTab id=1u64 title="Tab 1">
                                <Frame @test_id={"content.1"} />
                            </dock::DockTab>
                        </Show>
                    </dock::DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    let mut splitters = |shown: bool| {
        open.set(shown);
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let nodes = harness.accessible();
        nodes
            .iter()
            .filter(|node| node.role() == accesskit::Role::Splitter)
            .count()
    };
    assert_eq!(splitters(false), 0, "no bar is there to resize");
    assert_eq!(splitters(true), 1);
    assert_eq!(splitters(false), 0, "nor once the last tab closed");
}
